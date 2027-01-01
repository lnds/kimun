//! Duplicate code detection module.
//!
//! Finds repeated code blocks across files using content-hash based matching.
//! Normalizes lines (strips whitespace, filters non-code and import
//! declarations) before comparison, optionally excluding inline
//! `#[cfg(test)]` blocks. The detection algorithm
//! uses a sliding-window fingerprint to identify identical code sequences,
//! then groups them by severity (Critical for 3+ occurrences, Tolerable for 2).
pub(crate) mod detector;
pub(crate) mod report;

use std::borrow::Cow;
use std::collections::HashSet;
use std::error::Error;
use std::path::Path;

use crate::at_ref::RefTree;
use crate::git::GitRepo;
use crate::imports::without_imports;
use crate::lang::counter::LineKind;
use crate::lang::language::LanguageSpec;
use crate::util::read_and_classify;
use crate::walk::WalkConfig;
use detector::{NormalizedFile, NormalizedLine, detect_duplicates};
use report::{
    DuplicationMetrics, display_limit, print_detailed, print_json, print_short, print_summary,
    print_terse,
};

/// Normalize pre-read content (avoids re-reading the file). Import
/// declarations are left out unless `include_imports`.
pub(crate) fn normalize_content(
    lines: &[String],
    kinds: &[LineKind],
    spec: &LanguageSpec,
    include_imports: bool,
) -> Vec<NormalizedLine> {
    let kinds = if include_imports {
        Cow::Borrowed(kinds)
    } else {
        Cow::Owned(without_imports(lines, kinds, spec))
    };
    lines
        .iter()
        .zip(kinds.iter())
        .enumerate()
        .filter(|(_, (_, kind))| **kind == LineKind::Code)
        .map(|(i, (line, _))| NormalizedLine {
            original_line_number: i + 1,
            content: line.trim().to_string(),
        })
        .collect()
}

/// Read a file, classify its lines, and normalize code lines for duplication.
/// Returns `None` for binary files. Strips test blocks when `exclude_tests`.
pub(crate) fn normalize_file(
    path: &Path,
    spec: &LanguageSpec,
    exclude_tests: bool,
    include_imports: bool,
) -> Result<Option<NormalizedFile>, Box<dyn Error>> {
    let Some((lines, kinds)) = read_and_classify(path, spec, exclude_tests)? else {
        return Ok(None);
    };

    Ok(Some(NormalizedFile {
        path: path.to_path_buf(),
        lines: normalize_content(&lines, &kinds, spec, include_imports),
    }))
}

/// Compute duplication metrics for a given walk config without printing anything.
pub(crate) fn compute_metrics(cfg: &WalkConfig<'_>, min_lines: usize) -> DuplicationMetrics {
    analyze(cfg, min_lines, false).metrics
}

/// What the duplication analysis of a walk found.
struct Analysis {
    /// Whether the walk held any source file.
    has_files: bool,
    groups: Vec<detector::DuplicateGroup>,
    metrics: DuplicationMetrics,
}

fn analyze(cfg: &WalkConfig<'_>, min_lines: usize, quiet: bool) -> Analysis {
    let exclude_tests = cfg.exclude_tests();
    let mut files: Vec<NormalizedFile> = Vec::new();
    let mut total_code_lines: usize = 0;

    for (file_path, spec) in cfg.code_files() {
        match normalize_file(&file_path, spec, exclude_tests, cfg.include_imports) {
            Ok(Some(nf)) => {
                total_code_lines += nf.lines.len();
                files.push(nf);
            }
            Ok(None) => {} // binary, skip
            Err(err) => {
                eprintln!("warning: {}: {err}", file_path.display());
            }
        }
    }

    let groups = detect_duplicates(&files, min_lines, quiet);
    let duplicated_lines: usize = crate::dups::detector::duplicated_line_count(&groups);
    let largest_block = groups.iter().map(|g| g.line_count).max().unwrap_or(0);
    let files_with_dups: HashSet<&Path> = groups
        .iter()
        .flat_map(|g| g.locations.iter().map(|l| l.file_path.as_path()))
        .collect();

    let metrics = DuplicationMetrics {
        total_code_lines,
        duplicated_lines,
        duplicate_groups: groups.len(),
        files_with_duplicates: files_with_dups.len(),
        largest_block,
    };
    Analysis {
        has_files: !files.is_empty(),
        groups,
        metrics,
    }
}

/// Quality gate options for `km dups`.
/// All conditions are independent and checked after the report is printed.
#[derive(Debug, Clone, Default)]
pub struct DupsGate {
    /// Fail if the number of duplicate groups exceeds this limit.
    pub max_duplicates: Option<usize>,
    /// Fail if the duplicated-lines ratio exceeds this percentage.
    pub max_dup_ratio: Option<f64>,
    /// Fail if the current ratio is higher than at this git ref.
    pub fail_on_increase: Option<String>,
    /// Fail if there are more duplicated lines than at this git ref.
    pub fail_on_more_lines: Option<String>,
}

/// The duplication at `git_ref` and in the working tree. The ref is read by
/// the same rules as the working tree: a submodule it could not write is
/// left out of the working tree as well, whose metrics are then computed again.
fn against_ref(
    git_ref: &str,
    metrics: &DuplicationMetrics,
    cfg: &WalkConfig<'_>,
    min_lines: usize,
) -> Result<(DuplicationMetrics, DuplicationMetrics), Box<dyn Error>> {
    let repo = GitRepo::open(cfg.path)?;
    let at_ref = RefTree::write(&repo, cfg, git_ref)?;
    let ref_cfg = WalkConfig {
        path: &at_ref.path,
        filter: &at_ref.ref_filter,
        ..*cfg
    };
    let before = compute_metrics(&ref_cfg, min_lines);
    let after = if at_ref.left_out {
        let cfg = WalkConfig {
            filter: &at_ref.filter,
            ..*cfg
        };
        compute_metrics(&cfg, min_lines)
    } else {
        metrics.clone()
    };
    Ok((before, after))
}

/// Fail when the duplication ratio is higher `after` than `before`.
fn check_no_increase(
    before: &DuplicationMetrics,
    after: &DuplicationMetrics,
    git_ref: &str,
) -> Result<(), Box<dyn Error>> {
    let (before_ratio, after_ratio) = (before.percentage(), after.percentage());

    // Compare at 0.01% resolution (the display precision) to avoid spurious
    // failures from floating-point noise smaller than one display unit.
    if (after_ratio * 100.0).round() > (before_ratio * 100.0).round() {
        return Err(format!(
            "quality gate failed: duplication increased from {before_ratio:.2}% to {after_ratio:.2}% vs {git_ref}"
        )
        .into());
    }
    Ok(())
}

/// Fail when there are more duplicated lines `after` than `before`. Unlike
/// the ratio, the count does not move when code without copies is added or
/// removed.
fn check_no_more_lines(
    before: &DuplicationMetrics,
    after: &DuplicationMetrics,
    git_ref: &str,
) -> Result<(), Box<dyn Error>> {
    let (before, after) = (before.duplicated_lines, after.duplicated_lines);
    match after > before {
        true => Err(format!(
            "quality gate failed: duplicated lines increased from {before} to {after} vs {git_ref}"
        )
        .into()),
        false => Ok(()),
    }
}

/// A gate that compares the duplication at a git ref with the current one.
type AgainstRef = fn(&DuplicationMetrics, &DuplicationMetrics, &str) -> Result<(), Box<dyn Error>>;

/// Check quality gates after the report has been printed.
/// Returns an error if any gate condition is violated.
fn check_quality_gates(
    gate: &DupsGate,
    metrics: &DuplicationMetrics,
    groups: &[detector::DuplicateGroup],
    cfg: &WalkConfig<'_>,
    min_lines: usize,
) -> Result<(), Box<dyn Error>> {
    if gate.max_duplicates.is_some_and(|max| groups.len() > max) {
        let max = gate.max_duplicates.unwrap();
        return Err(format!(
            "quality gate failed: {} duplicate groups found (limit: {max})",
            groups.len()
        )
        .into());
    }

    if let Some(max_pct) = gate.max_dup_ratio {
        let actual_pct = metrics.percentage();
        if actual_pct > max_pct {
            return Err(format!(
                "quality gate failed: {actual_pct:.1}% duplication ratio exceeds limit of {max_pct:.1}%"
            )
            .into());
        }
    }

    let against = [
        (
            gate.fail_on_increase.as_deref(),
            check_no_increase as AgainstRef,
        ),
        (gate.fail_on_more_lines.as_deref(), check_no_more_lines),
    ];
    for (git_ref, check) in against {
        if let Some(git_ref) = git_ref {
            let (before, after) = against_ref(git_ref, metrics, cfg, min_lines)?;
            check(&before, &after, git_ref)?;
        }
    }

    Ok(())
}

/// Run the full duplication analysis pipeline: walk files, normalize,
/// detect duplicates, and print results (summary, detailed, or JSON).
///
/// Quality gates in `gate` are checked after the report is printed so CI
/// logs are always complete before any non-zero exit:
/// - `max_duplicates`: fails if the number of duplicate groups exceeds the
///   limit — `--max-duplicates 0` fails on any duplicate.
/// - `max_dup_ratio`: enforces a percentage ceiling — `--max-dup-ratio 5.0`
///   fails when more than 5% of code lines are duplicated.
/// - `fail_on_increase`: compares the current ratio against a git ref and
///   fails if duplication has grown since then.
/// - `fail_on_more_lines`: compares the duplicated lines against a git ref
///   and fails if there are more of them.
pub fn run(
    cfg: &WalkConfig<'_>,
    min_lines: usize,
    show_report: bool,
    show_all: bool,
    output: crate::options::OutputMode,
    gate: DupsGate,
) -> Result<(), Box<dyn Error>> {
    let Analysis {
        has_files,
        groups,
        metrics,
    } = analyze(cfg, min_lines, output == crate::options::OutputMode::Json);

    if !has_files {
        match output {
            crate::options::OutputMode::Json => print_json(&metrics, &[])?,
            _ => println!("No recognized source files found."),
        }
        return Ok(());
    }

    match output {
        crate::options::OutputMode::Json => {
            let limit = display_limit(groups.len(), show_all);
            print_json(&metrics, &groups[..limit])?;
        }
        crate::options::OutputMode::Short => print_short(&metrics),
        crate::options::OutputMode::Terse => print_terse(&metrics),
        crate::options::OutputMode::Github | crate::options::OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        crate::options::OutputMode::Table => {
            if show_report {
                let limit = display_limit(groups.len(), show_all);
                print_detailed(&metrics, &groups[..limit], groups.len());
            } else {
                print_summary(&metrics, &groups);
            }
        }
    }

    check_quality_gates(&gate, &metrics, &groups, cfg, min_lines)
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
