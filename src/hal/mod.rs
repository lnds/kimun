//! Halstead complexity metrics module.
//!
//! Tokenizes source code (excluding comments and multi-line strings),
//! counts distinct and total operators/operands, and computes volume,
//! difficulty, effort, estimated bugs, and implementation time.
//! Reference: Halstead, M.H. (1977) Elements of Software Science.
mod analyzer;
pub(crate) mod report;
mod rules;
mod signatures;
mod tokenizer;
mod type_decls;

use std::error::Error;
use std::path::Path;

use crate::code_view::CodeView;
use crate::lang::counter::LineKind;
use crate::lang::language::LanguageSpec;
use crate::report_helpers;
use crate::string_mask::code_view;
use crate::util::read_and_classify;
use crate::walk::WalkConfig;
use analyzer::compute;
use report::{FileHalsteadMetrics, print_json, print_report, print_short, print_terse};
use tokenizer::{count_tokens, rules_for};

/// Analyze pre-read content (avoids re-reading the file), through the
/// view of its code, which other measures of the file share.
pub(crate) fn analyze_view(code: &CodeView) -> Option<analyzer::HalsteadMetrics> {
    let spec = code.spec;
    let rules = rules_for(spec.name)?;
    let (lines, kinds) = code.read();
    let code_lines = measured_lines(lines, kinds, spec);
    if code_lines.is_empty() {
        return None;
    }
    let counts = count_tokens(&code_lines, rules, spec.line_comments);
    compute(&counts)
}

/// The lines Halstead reads: the code lines of `code_view`, which holds no
/// line from inside a string that spans lines, and outside the type-level
/// declarations of TypeScript and the type signatures of Haskell, which run
/// nothing.
fn measured_lines<'a>(
    lines: &'a [String],
    kinds: &[LineKind],
    spec: &LanguageSpec,
) -> Vec<&'a str> {
    let code: Vec<&str> = lines
        .iter()
        .zip(kinds)
        .filter_map(|(line, kind)| (*kind == LineKind::Code).then_some(line.as_str()))
        .collect();
    let types = match spec.name {
        "TypeScript" => type_decls::type_declaration_mask(&code),
        "Haskell" => signatures::signature_mask(&code),
        _ => return code,
    };
    code.into_iter()
        .zip(types)
        .filter(|(_, is_type)| !is_type)
        .map(|(line, _)| line)
        .collect()
}

/// Read a file from disk, classify lines, tokenize code, and compute
/// Halstead metrics. Returns `None` for binary or unsupported files.
pub(crate) fn analyze_file(
    path: &Path,
    spec: &LanguageSpec,
    exclude_tests: bool,
) -> Result<Option<FileHalsteadMetrics>, Box<dyn Error>> {
    let rules = match rules_for(spec.name) {
        Some(r) => r,
        None => return Ok(None),
    };

    let (lines, kinds) = match read_and_classify(path, spec, exclude_tests)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let (lines, kinds) = code_view(&lines, &kinds, spec);
    let code_lines = measured_lines(&lines, &kinds, spec);
    if code_lines.is_empty() {
        return Ok(None);
    }

    let counts = count_tokens(&code_lines, rules, spec.line_comments);
    let metrics = match compute(&counts) {
        Some(m) => m,
        None => return Ok(None),
    };

    Ok(Some(FileHalsteadMetrics {
        path: path.to_path_buf(),
        language: spec.name.to_string(),
        metrics,
    }))
}

/// Walk source files, compute Halstead metrics for each, sort by the
/// chosen metric (effort, volume, or bugs), and print results.
pub fn run(
    cfg: &WalkConfig<'_>,
    output: crate::options::OutputMode,
    top: Option<usize>,
    sort_by: &str,
) -> Result<(), Box<dyn Error>> {
    let mut results = cfg.collect_analysis(analyze_file);

    // Sort by chosen metric descending
    match sort_by {
        "volume" => results.sort_by(|a, b| {
            b.metrics
                .volume
                .partial_cmp(&a.metrics.volume)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        "bugs" => results.sort_by(|a, b| {
            b.metrics
                .bugs
                .partial_cmp(&a.metrics.bugs)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        _ => results.sort_by(|a, b| {
            b.metrics
                .effort
                .partial_cmp(&a.metrics.effort)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
    }

    report_helpers::output_results(
        &results,
        top,
        output,
        print_json,
        print_report,
        print_short,
        print_terse,
    )
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
