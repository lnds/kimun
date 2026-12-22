//! Only file names and measurements are emitted, never instruction text.
use super::Session;
use crate::{
    options::OutputMode,
    report_helpers::{print_json_stdout, shown_count, table},
};
use std::error::Error;

pub(super) fn print(
    s: &Session,
    output: OutputMode,
    top: Option<usize>,
) -> Result<(), Box<dyn Error>> {
    let count = |status| s.files.iter().filter(|file| file.status == status).count();
    let truncated = count("truncated");
    let exhausted = count("budget_exhausted");
    match output {
        OutputMode::Json => print_json_stdout(s)?,
        OutputMode::Short => println!(
            "context agent:codex bytes:{} budget:{} estimated_tokens:{} excluded:{} truncated:{truncated} budget_exhausted:{exhausted}",
            s.loaded_bytes, s.max_bytes, s.estimated_tokens, s.excluded
        ),
        OutputMode::Terse => {
            if s.excluded + truncated + exhausted > 0 {
                eprintln!(
                    "warning: partial context, see --format json for excluded or limited guides"
                );
            }
            println!("{}", s.estimated_tokens);
        }
        OutputMode::Table => show(s, top),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
    }
    Ok(())
}

fn show(s: &Session, top: Option<usize>) {
    println!(
        "Codex project simulation from {} — {}/{} bytes, ~{} tokens",
        s.directory.display(),
        s.loaded_bytes,
        s.max_bytes,
        s.estimated_tokens
    );
    if s.excluded != 0 {
        println!(
            "Partial estimate: {} guide(s) excluded. Later files may have less budget.",
            s.excluded
        );
    }
    let count = shown_count(OutputMode::Table, top, s.files.len());
    let rows: Vec<_> = s
        .files
        .iter()
        .take(count)
        .map(|g| {
            [
                g.path.display().to_string(),
                g.status.to_owned(),
                g.loaded_bytes.to_string(),
                g.estimated_tokens.to_string(),
            ]
        })
        .collect();
    table(
        "Project instructions (personal settings excluded)",
        ["File", "Status", "Bytes used", "Est. tokens"],
        &rows,
    );
}
