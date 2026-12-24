//! `km deps --check FILE`: the dependency graph checked against a policy
//! of forbidden edges, as a gate that fails on what the graph shows.
//!
//! The policy is a TOML file with `[[forbid]]` rules. Each rule names the
//! edges it forbids by two globs over the paths of the graph, relative to
//! the analysed directory and written with `/`: `from` the files that must
//! not depend, `to` the files they must not depend on. With `transitive`
//! the whole chain between the two counts, not only a direct edge; without
//! it only an edge between a `from` file and a `to` file does. Paths,
//! globs, kinds and counts are relative to the graph the command builds,
//! before any display filtering, and imports the extractor cannot resolve
//! are reported as a count, not as edges.

use std::collections::{HashMap, HashSet, VecDeque};
use std::error::Error;
use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};
use serde::{Deserialize, Serialize};

use crate::options::OutputMode;
use crate::report_helpers;
use crate::walk::WalkConfig;

use super::analyzer::{DepResult, UnsupportedLanguage};
use super::edges::{Edge, JsonEdge};
use super::{analyze, report};

/// A `[[forbid]]` rule of the policy file, as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    /// Unique name of the rule, for the report.
    name: String,
    /// Glob of the files that must not depend.
    from: String,
    /// Glob of the files they must not depend on.
    to: String,
    /// Whether a chain of any length between the two counts, not only a
    /// direct edge.
    #[serde(default)]
    transitive: bool,
}

/// The policy file: its `[[forbid]]` rules.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    forbid: Vec<Rule>,
}

/// A rule with its globs compiled.
#[derive(Debug)]
struct CompiledRule {
    rule: Rule,
    from: GlobMatcher,
    to: GlobMatcher,
}

/// A violation: the rule that forbids it and the chain of edges that shows
/// it, from the offending file to the forbidden one.
#[derive(Debug, Serialize)]
struct Violation<'a> {
    rule: &'a str,
    chain: Vec<JsonEdge>,
}

/// The check report: every violation, and what the graph could not see.
#[derive(Serialize)]
struct Report<'a> {
    violations: Vec<Violation<'a>>,
    unresolved_count: usize,
    unsupported: &'a [UnsupportedLanguage],
}

/// `path` written with `/` separators, as a policy glob reads it on every
/// system. A path that is not UTF-8 cannot be named by a glob: an error,
/// not a guess.
fn slash(path: &Path) -> Result<String, Box<dyn Error>> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 path in dependency graph: {}", path.display()))?;
    Ok(if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.to_owned()
    })
}

/// Compile a glob of a policy: `*` stays inside a path component, `**`
/// crosses directories.
fn compile_glob(pattern: &str) -> Result<GlobMatcher, globset::Error> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .backslash_escape(false)
        .build()
        .map(|glob| glob.compile_matcher())
}

/// Compile one `from`/`to` glob of a rule: non-blank and well-formed.
fn selector(
    file: &Path,
    rule: &str,
    which: &str,
    pattern: &str,
) -> Result<GlobMatcher, Box<dyn Error>> {
    if pattern.trim().is_empty() {
        return Err(format!(
            "policy {}: rule '{rule}': empty {which} glob",
            file.display()
        )
        .into());
    }
    compile_glob(pattern).map_err(|e| {
        format!(
            "policy {}: rule '{rule}': bad {which} glob '{pattern}': {e}",
            file.display()
        )
        .into()
    })
}

/// Read and validate the policy file: strict TOML, no unknown fields, no
/// blank or duplicate rule names, no empty globs, no empty rule set.
fn load(path: &Path) -> Result<Vec<CompiledRule>, Box<dyn Error>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read policy {}: {e}", path.display()))?;
    let policy: Policy = toml::from_str(&text)
        .map_err(|e| format!("cannot parse policy {}: {e}", path.display()))?;
    if policy.forbid.is_empty() {
        return Err(format!("policy {} names no [[forbid]] rules", path.display()).into());
    }
    let mut names = HashSet::new();
    let mut rules = Vec::with_capacity(policy.forbid.len());
    for rule in policy.forbid {
        if rule.name.trim().is_empty() {
            return Err(format!(
                "policy {}: a [[forbid]] rule has an empty name",
                path.display()
            )
            .into());
        }
        if !names.insert(rule.name.clone()) {
            return Err(format!(
                "policy {}: the rule '{}' is named twice",
                path.display(),
                rule.name
            )
            .into());
        }
        let from = selector(path, &rule.name, "from", &rule.from)?;
        let to = selector(path, &rule.name, "to", &rule.to)?;
        rules.push(CompiledRule { rule, from, to });
    }
    Ok(rules)
}

/// The graph as the check reads it: the slash path of every file, and for
/// every edge the indices of its ends.
struct Graph<'a> {
    paths: Vec<String>,
    edges: &'a [Edge],
    ends: Vec<(usize, usize)>,
    out: Vec<Vec<usize>>,
    inn: Vec<Vec<usize>>,
}

impl<'a> Graph<'a> {
    /// The graph of a result, keyed by the native paths of its entries so
    /// two spellings of one path cannot merge; the slash paths are for
    /// matching and display only.
    fn of(result: &'a DepResult) -> Result<Self, Box<dyn Error>> {
        let mut index = HashMap::with_capacity(result.entries.len());
        let mut paths = Vec::with_capacity(result.entries.len());
        for (i, entry) in result.entries.iter().enumerate() {
            index.insert(entry.path.as_path(), i);
            paths.push(slash(&entry.path)?);
        }
        // Every edge joins two files of `entries`, the graph building both
        // from the same list.
        let mut ends = Vec::with_capacity(result.edges.len());
        for edge in &result.edges {
            let node = |path: &Path| {
                index.get(path).copied().ok_or_else(|| {
                    format!(
                        "edge names '{}' which is not a file of the graph",
                        path.display()
                    )
                })
            };
            ends.push((node(&edge.from)?, node(&edge.to)?));
        }
        let mut out = vec![Vec::new(); paths.len()];
        let mut inn = vec![Vec::new(); paths.len()];
        for (i, &(from, to)) in ends.iter().enumerate() {
            out[from].push(i);
            inn[to].push(i);
        }
        Ok(Graph {
            paths,
            edges: &result.edges,
            ends,
            out,
            inn,
        })
    }
}

/// The edge as the report writes it: slash paths, the kind's name.
fn json_edge(graph: &Graph<'_>, edge_index: usize) -> JsonEdge {
    let (from, to) = graph.ends[edge_index];
    JsonEdge {
        from: graph.paths[from].clone(),
        to: graph.paths[to].clone(),
        kind: graph.edges[edge_index].kind.name(),
    }
}

/// The files of the graph a glob matches, as node indices sorted by path.
fn matching(graph: &Graph<'_>, glob: &GlobMatcher) -> Vec<usize> {
    let mut nodes: Vec<usize> = (0..graph.paths.len())
        .filter(|&i| glob.is_match(&graph.paths[i]))
        .collect();
    nodes.sort_by(|&a, &b| graph.paths[a].cmp(&graph.paths[b]));
    nodes
}

/// The direct violations of one rule: each edge whose ends the globs
/// match, once.
fn direct_violations<'a>(graph: &Graph<'a>, rule: &'a CompiledRule) -> Vec<Violation<'a>> {
    graph
        .edges
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let (from, to) = graph.ends[*i];
            rule.from.is_match(&graph.paths[from]) && rule.to.is_match(&graph.paths[to])
        })
        .map(|(i, _)| Violation {
            rule: rule.rule.name.as_str(),
            chain: vec![json_edge(graph, i)],
        })
        .collect()
}

/// Breadth-first distances over incoming edges from the targets: `dist[x]`
/// is the length of the shortest chain of edges from `x` to a target, and
/// `next[x]` the edge that continues it. `usize::MAX` marks the unreached.
fn reach(graph: &Graph<'_>, targets: &[usize]) -> (Vec<usize>, Vec<Option<usize>>) {
    const UNREACHED: usize = usize::MAX;
    let mut dist = vec![UNREACHED; graph.paths.len()];
    let mut next = vec![None; graph.paths.len()];
    let mut queue = VecDeque::new();
    for &target in targets {
        dist[target] = 0;
        queue.push_back(target);
    }
    while let Some(v) = queue.pop_front() {
        for &edge_index in &graph.inn[v] {
            let (u, _) = graph.ends[edge_index];
            if dist[u] == UNREACHED {
                dist[u] = dist[v] + 1;
                next[u] = Some(edge_index);
                queue.push_back(u);
            }
        }
    }
    (dist, next)
}

/// The transitive violations of one rule: for every `from` file, the
/// shortest chain of edges that reaches a `to` file.
///
/// Distances strictly decrease along a shown chain, so cycles cannot loop
/// it, and a `from` file that is itself a target still reports its real
/// edges rather than a zero-length match.
fn transitive_violations<'a>(
    graph: &Graph<'a>,
    rule: &'a CompiledRule,
    from_nodes: &[usize],
    to_nodes: &[usize],
) -> Vec<Violation<'a>> {
    const UNREACHED: usize = usize::MAX;
    let (dist, next) = reach(graph, to_nodes);
    let mut violations = Vec::new();
    for &source in from_nodes {
        // The outgoing edge with the smallest distance left to a target;
        // on a tie the first one in edge order wins.
        let first = graph.out[source]
            .iter()
            .copied()
            .filter(|&e| dist[graph.ends[e].1] != UNREACHED)
            .min_by_key(|&e| dist[graph.ends[e].1]);
        let Some(mut edge_index) = first else {
            continue;
        };
        let mut chain = Vec::new();
        loop {
            chain.push(json_edge(graph, edge_index));
            let (_, to) = graph.ends[edge_index];
            if dist[to] == 0 {
                break;
            }
            match next[to] {
                Some(next_edge) => edge_index = next_edge,
                None => break,
            }
        }
        violations.push(Violation {
            rule: rule.rule.name.as_str(),
            chain,
        });
    }
    violations
}

/// Every violation of the rules over the graph, in the order the rules
/// are written. An endpoint that matches no file of the graph is an error,
/// not a pass: a policy that cannot see its subjects proves nothing.
fn check<'a>(
    graph: &Graph<'a>,
    rules: &'a [CompiledRule],
) -> Result<Vec<Violation<'a>>, Box<dyn Error>> {
    let mut violations = Vec::new();
    for rule in rules {
        let from_nodes = matching(graph, &rule.from);
        let to_nodes = matching(graph, &rule.to);
        if from_nodes.is_empty() {
            return Err(format!(
                "rule '{}': no file of the graph matches the from glob '{}'",
                rule.rule.name, rule.rule.from
            )
            .into());
        }
        if to_nodes.is_empty() {
            return Err(format!(
                "rule '{}': no file of the graph matches the to glob '{}'",
                rule.rule.name, rule.rule.to
            )
            .into());
        }
        match rule.rule.transitive {
            true => violations.extend(transitive_violations(graph, rule, &from_nodes, &to_nodes)),
            false => violations.extend(direct_violations(graph, rule)),
        }
    }
    Ok(violations)
}

/// Print the violations as a table: the rule, then the chain of its edges
/// with the kind of each.
fn print_table(
    violations: &[Violation<'_>],
    unresolved: usize,
    unsupported_files: usize,
    unsupported: &[UnsupportedLanguage],
) {
    if violations.is_empty() {
        println!("Dependency check: no violations.");
    } else {
        println!("Dependency check: {} violation(s)", violations.len());
        println!("{}", report_helpers::separator(72));
        for violation in violations {
            println!("{}", violation.rule);
            if let Some(first) = violation.chain.first() {
                print!("  {}", first.from);
                for edge in &violation.chain {
                    print!(" -[{}]-> {}", edge.kind, edge.to);
                }
                println!();
            }
        }
        println!();
    }
    println!(
        "Skipped: {unresolved} unresolved import(s), {unsupported_files} file(s) in unsupported languages."
    );
    if let Some(note) = report::unsupported_note(unsupported) {
        println!("{note}");
    }
}

/// Run `km deps --check`: read the policy, check the graph it builds, print
/// the violations, and fail when there are any.
pub(super) fn run(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    file: &Path,
) -> Result<(), Box<dyn Error>> {
    let rules = load(file)?;
    let result = analyze(cfg);
    let graph = Graph::of(&result)?;
    let violations = check(&graph, &rules)?;
    let failed = !violations.is_empty();
    let count = violations.len();
    let unresolved = result.totals.unresolved;
    let unsupported_files: usize = result.unsupported.iter().map(|u| u.files).sum();

    match output {
        OutputMode::Json => {
            let report = Report {
                violations,
                unresolved_count: unresolved,
                unsupported: &result.unsupported,
            };
            report_helpers::print_json_stdout(&report)?;
        }
        OutputMode::Short => println!(
            "deps violations:{count} unresolved:{unresolved} unsupported:{unsupported_files}"
        ),
        OutputMode::Terse => println!("{count}"),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        OutputMode::Table => print_table(
            &violations,
            unresolved,
            unsupported_files,
            &result.unsupported,
        ),
    }

    match failed {
        true => Err(format!("dependency check failed: {count} violation(s)").into()),
        false => Ok(()),
    }
}

#[cfg(test)]
#[path = "policy_test.rs"]
mod tests;
