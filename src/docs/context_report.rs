//! `km docs context`: the context files read, and the output of the files,
//! the loads and the repeated lines.

use std::error::Error;

use chrono::DateTime;
use serde::Serialize;

use super::context::{Load, Role};
use super::context_files::{ContextReport, Unmeasured, collect};
use super::imports::Expansion;
use crate::options::OutputMode;
use crate::report_helpers::{self, table};
use crate::walk::WalkConfig;

impl ContextReport {
    /// A file as reports show it, under its own name though it links to
    /// another.
    fn shown(&self, file: usize) -> String {
        let path = &self.files[file].path;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match path.parent().map(report_helpers::shown) {
            Some(dir) if !dir.is_empty() && dir != "." => format!("{dir}/{name}"),
            _ => name.into_owned(),
        }
    }

    fn load_files(&self, load: &Load) -> Vec<String> {
        load.files.iter().map(|&f| self.shown(f)).collect()
    }
}

/// The context files of coding agents: their size, rules, repetition,
/// dead references and change.
pub fn run(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    top: Option<usize>,
    max_tokens: Option<usize>,
    with_imports: bool,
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
    match max_tokens {
        Some(max) => check_budget(&report, max, with_imports),
        None => Ok(()),
    }
}

fn check_budget(
    report: &ContextReport,
    max: usize,
    with_imports: bool,
) -> Result<(), Box<dyn Error>> {
    if report
        .unmeasured
        .iter()
        .any(|f| f.role == Role::Instructions)
    {
        return Err("cannot check --max-tokens: a direct instruction was not measured".into());
    }
    if with_imports {
        check_unmeasured_imports(report)?;
    }
    let kind = if with_imports { "estimated" } else { "direct" };
    let over: Vec<String> = report
        .loads
        .iter()
        .filter_map(|l| {
            let count = load_tokens(l, with_imports);
            (count > max)
                .then(|| format!("{} [{}] ({count} {kind} tokens)", directory(l), l.family))
        })
        .collect();
    if over.is_empty() {
        Ok(())
    } else {
        Err(format!("loads over --max-tokens: {}", over.join(", ")).into())
    }
}

fn load_tokens(load: &Load, with_imports: bool) -> usize {
    if with_imports {
        load.tokens + load.expansion.imported_tokens
    } else {
        load.tokens
    }
}

fn check_unmeasured_imports(report: &ContextReport) -> Result<(), Box<dyn Error>> {
    let missing: std::collections::BTreeSet<String> = report
        .loads
        .iter()
        .flat_map(|l| &l.expansion.unmeasured_imports)
        .map(|w| {
            format!(
                "{}:{} ({}: {})",
                w.file.display(),
                w.line,
                w.import,
                w.reason
            )
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = missing.into_iter().collect();
    Err(format!(
        "cannot check --max-tokens --with-imports: an existing import was not measured ({})",
        list.join(", ")
    )
    .into())
}

fn directory(load: &Load) -> String {
    match load.dir.as_os_str().is_empty() {
        true => ".".to_string(),
        false => load.dir.display().to_string(),
    }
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
    if report.files.is_empty() {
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
    let loads: Vec<[String; 6]> = report.loads[..limit(report.loads.len())]
        .iter()
        .map(|l| {
            [
                directory(l),
                l.family.to_string(),
                l.tokens.to_string(),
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
            "Imported",
            "Estimated",
            "Direct files",
        ],
        &loads,
    );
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
    agent: &'static str,
    tokens: usize,
    files: Vec<String>,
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
                agent: l.family,
                effective_tokens: l.tokens + l.expansion.imported_tokens,
                expansion: &l.expansion,
                tokens: l.tokens,
                files: report.load_files(l),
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
        "context files:{} tokens:{} max_load:{} rules:{} repeated:{} dead:{} max_effective:{} import_warnings:{} unmeasured:{}",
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
    );
}

#[cfg(test)]
#[path = "context_report_test.rs"]
mod tests;
