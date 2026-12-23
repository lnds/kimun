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
    let (lines, kinds) = match read_and_classify(path, spec, exclude_tests)? {
        Some(v) => v,
        None => return Ok(None),
    };

    Ok(Some(NormalizedFile {
        path: path.to_path_buf(),
        lines: normalize_content(&lines, &kinds, spec, include_imports),
    }))
}

/// Compute duplication metrics for a given walk config without printing anything.
pub(crate) fn compute_metrics(cfg: &WalkConfig<'_>, min_lines: usize) -> DuplicationMetrics {
    let exclude_tests = cfg.exclude_tests();
    let mut files: Vec<NormalizedFile> = Vec::new();
    let mut total_code_lines: usize = 0;

    for (file_path, spec) in cfg.code_files() {
        match normalize_file(&file_path, spec, exclude_tests, cfg.include_imports) {
            Ok(Some(nf)) => {
                total_code_lines += nf.lines.len();
                files.push(nf);
            }
            Ok(None) => {}
            Err(err) => {
                eprintln!("warning: {}: {err}", file_path.display());
            }
        }
    }

    let groups = detect_duplicates(&files, min_lines, false);
    let duplicated_lines: usize = crate::dups::detector::duplicated_line_count(&groups);
    let largest_block = groups.iter().map(|g| g.line_count).max().unwrap_or(0);
    let files_with_dups: HashSet<&Path> = groups
        .iter()
        .flat_map(|g| g.locations.iter().map(|l| l.file_path.as_path()))
        .collect();

    DuplicationMetrics {
        total_code_lines,
        duplicated_lines,
        duplicate_groups: groups.len(),
        files_with_duplicates: files_with_dups.len(),
        largest_block,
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
}

/// The share of code lines that are duplicated, as a percentage.
fn duplication_ratio(metrics: &DuplicationMetrics) -> f64 {
    if metrics.total_code_lines > 0 {
        metrics.duplicated_lines as f64 / metrics.total_code_lines as f64 * 100.0
    } else {
        0.0
    }
}

/// Fail when duplication is higher than at `git_ref`. The ref is read by
/// the same rules as the working tree: a submodule it could not write is
/// left out of the working tree as well, whose ratio is then computed again.
fn check_no_increase(
    git_ref: &str,
    metrics: &DuplicationMetrics,
    cfg: &WalkConfig<'_>,
    min_lines: usize,
) -> Result<(), Box<dyn Error>> {
    let repo = GitRepo::open(cfg.path)?;
    let at_ref = RefTree::write(&repo, cfg, git_ref)?;
    let ref_cfg = WalkConfig {
        path: &at_ref.path,
        filter: &at_ref.ref_filter,
        ..*cfg
    };
    let before_ratio = duplication_ratio(&compute_metrics(&ref_cfg, min_lines));
    let after_ratio = if at_ref.left_out {
        let cfg = WalkConfig {
            filter: &at_ref.filter,
            ..*cfg
        };
        duplication_ratio(&compute_metrics(&cfg, min_lines))
    } else {
        duplication_ratio(metrics)
    };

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
        let actual_pct = duplication_ratio(metrics);
        if actual_pct > max_pct {
            return Err(format!(
                "quality gate failed: {actual_pct:.1}% duplication ratio exceeds limit of {max_pct:.1}%"
            )
            .into());
        }
    }

    if let Some(git_ref) = gate.fail_on_increase.as_deref() {
        check_no_increase(git_ref, metrics, cfg, min_lines)?;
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
pub fn run(
    cfg: &WalkConfig<'_>,
    min_lines: usize,
    show_report: bool,
    show_all: bool,
    output: crate::options::OutputMode,
    gate: DupsGate,
) -> Result<(), Box<dyn Error>> {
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

    if files.is_empty() {
        match output {
            crate::options::OutputMode::Json => {
                let metrics = DuplicationMetrics {
                    total_code_lines: 0,
                    duplicated_lines: 0,
                    duplicate_groups: 0,
                    files_with_duplicates: 0,
                    largest_block: 0,
                };
                print_json(&metrics, &[])?;
            }
            _ => {
                println!("No recognized source files found.");
            }
        }
        return Ok(());
    }

    let groups = detect_duplicates(
        &files,
        min_lines,
        output == crate::options::OutputMode::Json,
    );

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

    // Always print first so CI logs show the full report before any gate error.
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
