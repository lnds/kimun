//! Dependency graph analysis: internal module coupling via import parsing.
//!
//! Walks source files, extracts import/use/require statements per language,
//! resolves them to project-relative paths, and builds a directed graph.
//! Reports fan-in (how many files import this), fan-out (how many files this
//! imports), and detects dependency cycles using Tarjan's SCC algorithm.

mod analyzer;
mod apart;
mod args;
mod c_family;
mod c_like;
mod c_like_reader;
mod csharp;
mod csharp_extensions;
mod edges;
mod elixir;
mod elixir_attributes;
mod elixir_calls;
mod elixir_compile;
mod elixir_directives;
mod elixir_functions;
mod elixir_literals;
mod elixir_using;
mod extractor;
mod golang;
mod golang_source;
pub mod graph;
pub mod heex;
mod java;
mod javascript;
mod javascript_config;
mod javascript_imports;
mod kaikai;
pub mod layout;
mod markdown;
mod matrix;
mod matrix_html;
mod matrix_inside;
mod matrix_json;
mod matrix_output;
mod matrix_text;
mod matrix_tree;
mod phoenix;
mod policy;
mod python;
mod python_blocks;
mod python_names;
mod python_uses;
mod report;
pub mod routes;
mod ruby;
mod ruby_files;
mod ruby_literals;
mod rust;
mod rust_crates;
mod terraform;
mod types;

pub use args::DepsArgs;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::{Path, PathBuf};

use crate::util::read_lossy;
use crate::walk::{self, WalkConfig};

use analyzer::{DepEntry, DepResult, Totals, UnsupportedLanguage, build_graph};
pub use elixir::defines as elixir_modules;
pub use elixir_calls::Calls;
pub use elixir_functions::functions as elixir_functions;
pub use extractor::is_supported;
use graph::{FileGraph, Source};
use layout::{Layout, is_manifest};
pub use matrix::Expand;
pub use python_names::defined as python_names;

/// Count the skipped files per language, largest group first.
fn count_unsupported(skipped: &[(PathBuf, String)]) -> Vec<UnsupportedLanguage> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (_, language) in skipped {
        *counts.entry(language).or_default() += 1;
    }
    let mut unsupported: Vec<UnsupportedLanguage> = counts
        .into_iter()
        .map(|(language, files)| UnsupportedLanguage {
            language: language.to_string(),
            files,
        })
        .collect();
    unsupported.sort_by(|a, b| {
        b.files
            .cmp(&a.files)
            .then_with(|| a.language.cmp(&b.language))
    });
    unsupported
}

/// Walk files, extract and resolve their imports, and build the dependency graph.
pub(super) fn analyze(cfg: &WalkConfig<'_>) -> DepResult {
    // Collect all source files with their language. A file whose language has
    // no import extractor stays out of the graph: listing it with zero
    // dependencies would pass an unmeasured file off as a measured one.
    // Documents and Terraform modules enter only when `--kind` asks for them.
    let kinds = cfg.filter.kinds();
    let chosen = |language: &str| match language {
        "Markdown" => kinds.chose(crate::kind::Kind::Docs),
        "Terraform" => kinds.chose(crate::kind::Kind::Infra),
        _ => false,
    };
    let (all_files, skipped): (Vec<_>, Vec<_>) =
        walk::source_files(cfg.path, cfg.exclude_tests(), cfg.filter)
            .into_iter()
            .map(|(p, spec)| {
                let rel = p.strip_prefix(cfg.path).unwrap_or(&p).to_path_buf();
                (rel, spec.name.to_string())
            })
            .partition(|(_, language)| is_supported(language) || chosen(language));
    let unsupported = count_unsupported(&skipped);

    // Build a set of known project-relative paths for fast lookup during resolution.
    // Skipped files stay in it: resolvers look for manifests such as `kai.toml`.
    let file_set: HashSet<PathBuf> = all_files
        .iter()
        .chain(&skipped)
        .map(|(p, _)| p.clone())
        .collect();

    // A file that cannot be read stays in the graph, with nothing to say.
    let sources: Vec<Source> = all_files
        .iter()
        .map(|(rel_path, language)| Source {
            path: rel_path.clone(),
            language: language.clone(),
            text: read_lossy(&cfg.path.join(rel_path)).unwrap_or_default(),
            templates: Vec::new(),
        })
        .collect();
    let mut manifests: Vec<(PathBuf, String)> = skipped
        .iter()
        .filter(|(path, _)| is_manifest(path))
        .map(|(path, _)| {
            let text = std::fs::read_to_string(cfg.path.join(path)).unwrap_or_default();
            (path.clone(), text)
        })
        .collect();
    // `go.mod` has no language, so the walk above does not find it.
    if all_files.iter().any(|(_, language)| language == "Go") {
        let go_mod = |path: &Path| path.file_name().is_some_and(|name| name == "go.mod");
        let walked = |(path, _): &(PathBuf, String)| walk::reaches(cfg.path, path, cfg.filter);
        manifests.extend(
            crate::projects::files_on_disk(cfg.path, go_mod)
                .into_iter()
                .filter(walked),
        );
    }
    let layout = Layout {
        known: file_set,
        ..Layout::default()
    }
    .with_manifests(manifests.iter().map(|(p, t)| (p.as_path(), t.as_str())));
    // One directory is analysed, with no manifests to tell projects apart.
    let graph = FileGraph::build(&sources, &layout, &|_, _| false);

    let mut result = build_graph(&all_files, &graph.kinded_edges());
    // The graph holds the files in the order of `all_files`, as the entries.
    for (entry, imports) in result.entries.iter_mut().zip(graph.unresolved) {
        entry.unresolved = imports;
    }
    result.totals = Totals::of(&result.entries);
    result.unsupported = unsupported;
    result
}

/// Order entries by the requested key. Any other key means fan-out
/// descending, then fan-in descending.
fn sort_entries(entries: &mut [DepEntry], sort_by: &str) {
    match sort_by {
        "fan-in" => entries.sort_by_key(|e| Reverse(e.fan_in)),
        "fan-out" => entries.sort_by_key(|e| Reverse(e.fan_out)),
        _ => entries.sort_by(|a, b| {
            b.fan_out
                .cmp(&a.fan_out)
                .then_with(|| b.fan_in.cmp(&a.fan_in))
        }),
    }
}

/// Turn the paths of `result`, relative to the analyzed directory `root`,
/// into the paths every report shows (`report_helpers::shown`).
pub(super) fn show_paths(result: &mut DepResult, root: &Path) {
    let show = |path: &Path| PathBuf::from(crate::report_helpers::shown(&root.join(path)));
    for entry in &mut result.entries {
        entry.path = show(&entry.path);
    }
    for cycle in &mut result.cycles {
        for path in cycle.iter_mut() {
            *path = show(path);
        }
    }
    for edge in &mut result.edges {
        edge.from = show(&edge.from);
        edge.to = show(&edge.to);
    }
}

/// The entries to display: every file in a cycle, or else the first `top`.
fn visible_entries(entries: &[DepEntry], cycles_only: bool, top: usize) -> Vec<&DepEntry> {
    if cycles_only {
        entries.iter().filter(|e| e.in_cycle).collect()
    } else {
        entries.iter().take(top).collect()
    }
}

/// Run `km deps`: the matrix when asked for, else the table.
pub fn run(
    cfg: &WalkConfig<'_>,
    output: crate::options::OutputMode,
    args: &crate::deps::DepsArgs,
) -> Result<(), Box<dyn Error>> {
    if let Some(file) = &args.check {
        return policy::run(cfg, output, file);
    }
    match args.matrix {
        true => {
            let expand = Expand::of(args.depth, args.focus.as_deref());
            matrix_output::run(cfg, output, args, &expand)
        }
        false => run_table(cfg, output, args.cycles_only, &args.sort_by, args.top),
    }
}

/// Run dependency graph analysis: walk files, extract imports, build graph, output.
fn run_table(
    cfg: &WalkConfig<'_>,
    output: crate::options::OutputMode,
    cycles_only: bool,
    sort_by: &str,
    top: Option<usize>,
) -> Result<(), Box<dyn Error>> {
    let mut result = analyze(cfg);
    show_paths(&mut result, cfg.path);

    sort_entries(&mut result.entries, sort_by);
    let limit = crate::report_helpers::shown_count(output, top, result.entries.len());
    let entries = visible_entries(&result.entries, cycles_only, limit);

    match output {
        crate::options::OutputMode::Json => {
            let filtered = DepResult {
                entries: entries.iter().map(|e| (*e).clone()).collect(),
                cycles: result.cycles.clone(),
                unsupported: result.unsupported.clone(),
                totals: result.totals,
                edges: edges::leaving(&result.edges, &entries),
            };
            report::print_json(&filtered)
        }
        crate::options::OutputMode::Short => {
            report::print_short(&result);
            Ok(())
        }
        crate::options::OutputMode::Terse => {
            report::print_terse(&result);
            Ok(())
        }
        crate::options::OutputMode::Github | crate::options::OutputMode::Codeclimate => {
            Err(crate::options::ERR_CI_FORMAT_ONLY.into())
        }
        crate::options::OutputMode::Table => {
            let entries_vec: Vec<DepEntry> = entries.into_iter().cloned().collect();
            report::print_report(&entries_vec, &result);
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
