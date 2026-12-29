//! What makes `km docs context` fail, for CI.

use std::collections::BTreeSet;
use std::error::Error;

use super::context::Role;
use super::context_files::ContextReport;
use super::guides::Unmeasured;
use super::loads::Load;

/// What makes the command fail, for CI.
#[derive(Default)]
pub struct Gates {
    pub max_tokens: Option<usize>,
    /// Count local imports in `max_tokens`.
    pub with_imports: bool,
    pub fail_on_truncated: bool,
}

impl Gates {
    pub fn check(&self, report: &ContextReport) -> Result<(), Box<dyn Error>> {
        if let Some(max) = self.max_tokens {
            check_budget(report, max, self.with_imports)?;
        }
        match self.fail_on_truncated {
            true => check_truncated(report),
            false => Ok(()),
        }
    }
}

/// Fail when a file of instructions could not be read: a gate cannot pass
/// on what it did not measure.
fn check_measured(report: &ContextReport, flag: &str) -> Result<(), Box<dyn Error>> {
    let missing = |f: &Unmeasured| f.role == Role::Instructions;
    match report.unmeasured.iter().any(missing) {
        true => Err(format!("cannot check {flag}: a direct instruction was not measured").into()),
        false => Ok(()),
    }
}

/// Fail when the budget of an agent cuts a file of a load or leaves it out.
fn check_truncated(report: &ContextReport) -> Result<(), Box<dyn Error>> {
    check_measured(report, "--fail-on-truncated")?;
    let cut: Vec<String> = report
        .loads
        .iter()
        .flat_map(|load| load.left_out.iter().map(move |left| (load, left)))
        .filter(|(_, left)| left.reason.is_cut())
        .map(|(load, left)| {
            let (dir, file) = (load.directory(), report.guides[left.file].shown());
            format!("{dir} [{}] ({file}: {})", load.agent, left.reason.name())
        })
        .collect();
    match cut.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "loads over the max_bytes of their agent: {}",
            cut.join(", ")
        )
        .into()),
    }
}

fn check_budget(
    report: &ContextReport,
    max: usize,
    with_imports: bool,
) -> Result<(), Box<dyn Error>> {
    check_measured(report, "--max-tokens")?;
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
                .then(|| format!("{} [{}] ({count} {kind} tokens)", l.directory(), l.agent))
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
    let missing: BTreeSet<String> = report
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
