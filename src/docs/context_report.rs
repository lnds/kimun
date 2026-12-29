//! `km docs context`: the context files read, and the output of the files,
//! the loads and the repeated lines.

use std::error::Error;

use chrono::DateTime;
use serde::Serialize;

use super::context::Role;
use super::context_files::{ContextReport, collect};
use super::context_gates::Gates;
use super::guides::Unmeasured;
use super::imports::Expansion;
use super::loads::{Load, Reason, shown};
use crate::options::OutputMode;
use crate::report_helpers::{self, table};
use crate::walk::WalkConfig;

impl ContextReport {
    fn shown(&self, file: usize) -> String {
        shown(&self.files[file].path)
    }

    fn load_files(&self, load: &Load) -> Vec<String> {
        load.files.iter().map(|&f| self.guides[f].shown()).collect()
    }
}

/// The context files of coding agents: their size, rules, repetition,
/// dead references and change.
pub fn run(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    top: Option<usize>,
    gates: &Gates,
) -> Result<(), Box<dyn Error>> {
    let report = collect(cfg)?;
    match output {
        OutputMode::Json => print_json(&report)?,
        OutputMode::Short => print_short(&report),
        OutputMode::Terse => println!("{}", report.loads.first().map_or(0, |l| l.tokens)),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        OutputMode::Table => print_report(&report, top),
    }
    for file in &report.unmeasured {
        eprintln!(
            "warning: context file {} not measured ({})",
            file.path.display(),
            file.reason
        );
    }
    gates.check(&report)
}

fn date(time: Option<i64>) -> String {
    time.and_then(|t| DateTime::from_timestamp(t, 0))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn count(value: Option<usize>) -> String {
    value.map_or_else(|| "-".to_string(), |v| v.to_string())
}

pub fn print_report(report: &ContextReport, top: Option<usize>) {
    if report.files.is_empty() && report.loads.is_empty() {
        println!("No context files of coding agents found.");
        return;
    }
    let limit = |total| report_helpers::shown_count(OutputMode::Table, top, total);
    let files: Vec<[String; 7]> = report.files[..limit(report.files.len())]
        .iter()
        .enumerate()
        .map(|(i, f)| {
            [
                report.shown(i),
                f.role.name().to_string(),
                f.tokens.to_string(),
                f.rules.to_string(),
                f.dead.to_string(),
                count(f.commits),
                date(f.changed),
            ]
        })
        .collect();
    table(
        "Agent context — files loaded into a coding agent's context (tokens ≈ characters / 4)",
        [
            "File", "Role", "Tokens", "Rules", "Dead", "Commits", "Changed",
        ],
        &files,
    );
    let loads: Vec<[String; 7]> = report.loads[..limit(report.loads.len())]
        .iter()
        .map(|l| {
            [
                l.directory(),
                l.agent.clone(),
                l.tokens.to_string(),
                l.loaded_tokens.to_string(),
                l.expansion.imported_tokens.to_string(),
                (l.tokens + l.expansion.imported_tokens).to_string(),
                report.load_files(l).join(", "),
            ]
        })
        .collect();
    table(
        "Estimated loads — local imports for Claude only",
        [
            "Directory",
            "Agent",
            "Direct",
            "Loaded",
            "Imported",
            "Estimated",
            "Direct files",
        ],
        &loads,
    );
    print_left_out(report, &limit);
    let warnings: std::collections::BTreeSet<_> = report
        .loads
        .iter()
        .flat_map(|load| &load.expansion.import_warnings)
        .collect();
    if !warnings.is_empty() {
        let rows: Vec<_> = warnings
            .iter()
            .take(limit(warnings.len()))
            .map(|w| {
                [
                    w.file.display().to_string(),
                    w.line.to_string(),
                    w.import.clone(),
                    w.reason.to_owned(),
                ]
            })
            .collect();
        table(
            "Unresolved Claude imports",
            ["Source", "Line", "Import", "Reason"],
            &rows,
        );
    }
    let repeated: Vec<[String; 2]> = report.repeated[..limit(report.repeated.len())]
        .iter()
        .map(|r| {
            let text: String = r.text.chars().take(60).collect();
            let mut files: Vec<String> = r.places.iter().map(|p| report.shown(p.0)).collect();
            files.dedup();
            let more = match files.len() > 2 {
                true => format!(" (+{})", files.len() - 2),
                false => String::new(),
            };
            files.truncate(2);
            [text, files.join(", ") + &more]
        })
        .collect();
    table(
        "Repeated — lines found in more than one context file",
        ["Line", "Files"],
        &repeated,
    );
}

/// The files of the loads that are not read, or not whole.
fn print_left_out(report: &ContextReport, limit: &dyn Fn(usize) -> usize) {
    let rows: Vec<[String; 6]> = report
        .loads
        .iter()
        .flat_map(|load| load.left_out.iter().map(move |left| (load, left)))
        .map(|(load, left)| {
            [
                load.directory(),
                load.agent.clone(),
                report.guides[left.file].shown(),
                left.reason.name().to_string(),
                count(left.bytes),
                left.loaded_bytes.to_string(),
            ]
        })
        .collect();
    if !rows.is_empty() {
        table(
            "Not loaded whole — another file won, or the bytes of the agent ran out",
            ["Directory", "Agent", "File", "Reason", "Bytes", "Loaded"],
            &rows[..limit(rows.len())],
        );
    }
}

#[derive(Serialize)]
struct JsonFile {
    path: String,
    role: Role,
    tokens: usize,
    rules: usize,
    dead_references: usize,
    commits: Option<usize>,
    changed: Option<String>,
}

#[derive(Serialize)]
struct JsonLoad<'a> {
    effective_tokens: usize,
    #[serde(flatten)]
    expansion: &'a Expansion,
    directory: String,
    agent: &'a str,
    /// Of the files whole, whatever fits in the budget of the agent.
    tokens: usize,
    loaded_tokens: usize,
    files: Vec<String>,
    left_out: Vec<JsonLeftOut>,
}

#[derive(Serialize)]
struct JsonLeftOut {
    file: String,
    reason: Reason,
    bytes: Option<usize>,
    loaded_bytes: usize,
}

#[derive(Serialize)]
struct JsonPlace {
    file: String,
    line: usize,
}

#[derive(Serialize)]
struct JsonRepeated {
    text: String,
    places: Vec<JsonPlace>,
}

#[derive(Serialize)]
struct JsonContext<'a> {
    unmeasured: &'a [Unmeasured],
    schema_version: u8,
    files: Vec<JsonFile>,
    loads: Vec<JsonLoad<'a>>,
    repeated: Vec<JsonRepeated>,
}

pub fn print_json(report: &ContextReport) -> Result<(), Box<dyn Error>> {
    report_helpers::print_json_stdout(&json(report))
}

fn json(report: &ContextReport) -> JsonContext<'_> {
    JsonContext {
        unmeasured: &report.unmeasured,
        schema_version: 1,
        files: report
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| JsonFile {
                path: report.shown(i),
                role: f.role,
                tokens: f.tokens,
                rules: f.rules,
                dead_references: f.dead,
                commits: f.commits,
                changed: f.changed.map(|t| date(Some(t))),
            })
            .collect(),
        loads: report
            .loads
            .iter()
            .map(|l| JsonLoad {
                directory: l.dir.display().to_string(),
                agent: &l.agent,
                effective_tokens: l.tokens + l.expansion.imported_tokens,
                expansion: &l.expansion,
                tokens: l.tokens,
                loaded_tokens: l.loaded_tokens,
                files: report.load_files(l),
                left_out: l
                    .left_out
                    .iter()
                    .map(|left| JsonLeftOut {
                        file: report.guides[left.file].shown(),
                        reason: left.reason,
                        bytes: left.bytes,
                        loaded_bytes: left.loaded_bytes,
                    })
                    .collect(),
            })
            .collect(),
        repeated: report
            .repeated
            .iter()
            .map(|r| JsonRepeated {
                text: r.text.clone(),
                places: r
                    .places
                    .iter()
                    .map(|&(file, line)| JsonPlace {
                        file: report.shown(file),
                        line,
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub fn print_short(report: &ContextReport) {
    println!(
        "context files:{} tokens:{} max_load:{} rules:{} repeated:{} dead:{} max_effective:{} import_warnings:{} unmeasured:{} truncated:{}",
        report.files.len(),
        report.files.iter().map(|f| f.tokens).sum::<usize>(),
        report.loads.first().map_or(0, |l| l.tokens),
        report.files.iter().map(|f| f.rules).sum::<usize>(),
        report.repeated.len(),
        report.files.iter().map(|f| f.dead).sum::<usize>(),
        report
            .loads
            .iter()
            .map(|l| l.tokens + l.expansion.imported_tokens)
            .max()
            .unwrap_or_default(),
        report
            .loads
            .iter()
            .map(|l| l.expansion.import_warnings.len())
            .sum::<usize>(),
        report.unmeasured.len(),
        report
            .loads
            .iter()
            .flat_map(|l| &l.left_out)
            .filter(|left| left.reason.is_cut())
            .count(),
    );
}

#[cfg(test)]
#[path = "context_report_test.rs"]
mod tests;
