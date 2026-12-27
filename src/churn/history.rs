//! `km churn --velocity` and `km churn --fixes`: what the history says
//! about change, over windows and commit subjects, in one pass over the
//! commits that touched the analysed files.
//!
//! Both modes share the file set of `km churn`: the code files under the
//! analysed path, named as at HEAD. Commits are visited newest first with
//! renames followed, so a moved file's older commits count for it, and a
//! pure move is no change.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::PathBuf;

use serde::Serialize;

use crate::git::GitRepo;
use crate::options::OutputMode;
use crate::util::parse_since;
use crate::walk::{self, WalkConfig};

use super::history_report;

/// The churn modes `km churn` offers: `--velocity DAYS`, `--fixes`, or
/// the default change-frequency report. Clap keeps `--velocity` and
/// `--fixes` apart, so `(Some, true)` cannot arrive.
pub fn select(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    top: Option<usize>,
    sort_by: &str,
    since: Option<&str>,
    velocity: Option<std::num::NonZeroU32>,
    fixes: bool,
) -> Result<(), Box<dyn Error>> {
    match (velocity, fixes) {
        (Some(days), _) => self::velocity(cfg, output, top, days.get()),
        (None, true) => self::fixes(cfg, output, top, since),
        _ => super::run(cfg, output, top, sort_by, since),
    }
}

/// The code files under the analysed path as git-relative paths: the set
/// a history pass counts for.
fn eligible(cfg: &WalkConfig<'_>) -> Result<(GitRepo, HashSet<PathBuf>), Box<dyn Error>> {
    let git = GitRepo::open(cfg.path)
        .map_err(|e| format!("not a git repository (or any parent): {e}"))?;
    let (walk_root, prefix) = git.walk_prefix(cfg.path)?;
    let paths = walk::code_files(&walk_root, cfg.exclude_tests(), cfg.filter)
        .into_iter()
        .map(|(path, _)| GitRepo::to_git_path(&walk_root, &prefix, &path))
        .collect();
    Ok((git, paths))
}

/// Which side of the split a commit time falls on. The windows are
/// `(begin, split]` previous and `(split, end]` recent: a commit exactly
/// on a boundary belongs to the window it closes, and one at `begin` or
/// beyond `end` counts for neither.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Window {
    Previous,
    Recent,
}

fn window_of(time: i64, begin: i64, split: i64, end: i64) -> Option<Window> {
    if time <= begin || time > end {
        return None;
    }
    Some(match time <= split {
        true => Window::Previous,
        false => Window::Recent,
    })
}

/// One file's commits in the two windows of `--velocity`.
#[derive(Serialize)]
pub(super) struct VelocityRow {
    pub(super) path: String,
    pub(super) recent: u64,
    pub(super) previous: u64,
    pub(super) delta_per_week: f64,
    pub(super) days: u32,
    /// Unix seconds of the newest commit: the anchor the windows end at.
    pub(super) anchor: i64,
}

/// `km churn --velocity DAYS`: commits per file in the last `days` days
/// against the `days` before them, both measured back from HEAD.
pub fn velocity(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    top: Option<usize>,
    days: u32,
) -> Result<(), Box<dyn Error>> {
    let (git, eligible) = eligible(cfg)?;
    let span = i64::from(days) * 86_400;
    let end = git
        .head_time()
        .map_err(|e| format!("cannot read the HEAD commit: {e}"))?;
    let split = end.saturating_sub(span);
    let begin = split.saturating_sub(span);

    // (previous, recent) touches per file.
    let mut counts: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    let mut saw_previous = false;
    git.visit_changes(Some(begin), |commit, paths| {
        let time = commit.time().seconds();
        if let Some(window) = window_of(time, begin, split, end) {
            saw_previous |= window == Window::Previous;
            for path in &paths {
                if eligible.contains(path) {
                    let entry = counts.entry(path.clone()).or_default();
                    match window {
                        Window::Previous => entry.0 += 1,
                        Window::Recent => entry.1 += 1,
                    }
                }
            }
        }
    })?;

    if !saw_previous {
        eprintln!(
            "note: no non-merge commits observed in the previous window; \
             the available history may be shorter than both windows"
        );
    }

    let mut rows: Vec<VelocityRow> = counts
        .into_iter()
        .map(|(path, (previous, recent))| VelocityRow {
            delta_per_week: (recent as f64 - previous as f64) * 7.0 / f64::from(days),
            path: path.display().to_string(),
            recent,
            previous,
            days,
            anchor: end,
        })
        .collect();
    rows.sort_by(|a, b| {
        (b.recent as i64 - b.previous as i64)
            .cmp(&(a.recent as i64 - a.previous as i64))
            .then_with(|| a.path.cmp(&b.path))
    });

    let shown = crate::report_helpers::shown_count(output, top, rows.len());
    match output {
        OutputMode::Json => history_report::print_json_velocity(&rows[..shown])?,
        OutputMode::Short => history_report::print_short_velocity(&rows, days),
        OutputMode::Terse => history_report::print_terse(rows.first().map(|r| r.path.as_str())),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        OutputMode::Table => history_report::print_table_velocity(
            &rows[..shown],
            rows.len(),
            days,
            begin,
            split,
            end,
        ),
    }
    Ok(())
}

/// Whether a commit subject carries a fix label: it begins, after ASCII
/// case and leading whitespace are set aside, with `fix`, `fixes`,
/// `fixed`, `bugfix` or `hotfix`, followed by the end of the line,
/// whitespace, `:`, `!:` or `(scope):` / `(scope)!:`. `fixture`,
/// `prefix`, `docs: fix`, a `Revert` subject and a fix word only in the
/// body do not count: a label is not proof of a defect.
fn is_fix_subject(subject: &str) -> bool {
    let line = subject.trim_start().to_ascii_lowercase();
    ["bugfix", "hotfix", "fixed", "fixes", "fix"]
        .iter()
        .any(|word| line.strip_prefix(word).is_some_and(fix_boundary))
}

/// What may follow the fix word: nothing or whitespace (the word used as
/// a verb), `:`, `!:` or a `(scope)` then `:` or `!:`.
fn fix_boundary(rest: &str) -> bool {
    if rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace()) || rest.starts_with(':') {
        return true;
    }
    if let Some(after_bang) = rest.strip_prefix('!') {
        return after_bang.starts_with(':');
    }
    if rest.starts_with('(')
        && let Some(close) = rest.find(')')
    {
        let after = &rest[close + 1..];
        return after.strip_prefix('!').unwrap_or(after).starts_with(':');
    }
    false
}

/// One file's fix-labelled commits among its touches.
#[derive(Serialize)]
pub(super) struct FixRow {
    pub(super) path: String,
    /// Every commit that touched the file.
    pub(super) commits: u64,
    /// The touches whose subject carries a fix label.
    pub(super) fix_commits: u64,
    /// `fix_commits / commits`.
    pub(super) fix_share: f64,
    /// Full hashes of the fix-labelled commits, newest first.
    pub(super) fix_ids: Vec<String>,
}

/// `km churn --fixes`: the commits whose subject starts with a fix
/// label, per file, over the commits `since` selects.
pub fn fixes(
    cfg: &WalkConfig<'_>,
    output: OutputMode,
    top: Option<usize>,
    since: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let (git, eligible) = eligible(cfg)?;
    let since_ts = since.map(parse_since).transpose()?;

    struct Tally {
        commits: u64,
        fix_commits: u64,
        fix_ids: Vec<String>,
    }
    let mut tallies: HashMap<PathBuf, Tally> = HashMap::new();
    git.visit_changes(since_ts, |commit, paths| {
        let subject = String::from_utf8_lossy(commit.message_bytes());
        let fix = subject.lines().next().is_some_and(is_fix_subject);
        let id = commit.id().to_string();
        for path in &paths {
            if !eligible.contains(path) {
                continue;
            }
            let tally = tallies.entry(path.clone()).or_insert(Tally {
                commits: 0,
                fix_commits: 0,
                fix_ids: Vec::new(),
            });
            tally.commits += 1;
            if fix {
                tally.fix_commits += 1;
                tally.fix_ids.push(id.clone());
            }
        }
    })?;

    // Only files with a fix-labelled commit are listed.
    let mut rows: Vec<FixRow> = tallies
        .into_iter()
        .filter(|(_, tally)| tally.fix_commits > 0)
        .map(|(path, tally)| FixRow {
            fix_share: tally.fix_commits as f64 / tally.commits as f64,
            path: path.display().to_string(),
            commits: tally.commits,
            fix_commits: tally.fix_commits,
            fix_ids: tally.fix_ids,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.fix_commits
            .cmp(&a.fix_commits)
            .then_with(|| a.path.cmp(&b.path))
    });

    let shown = crate::report_helpers::shown_count(output, top, rows.len());
    match output {
        OutputMode::Json => history_report::print_json_fixes(&rows[..shown])?,
        OutputMode::Short => history_report::print_short_fixes(&rows),
        OutputMode::Terse => history_report::print_terse(rows.first().map(|r| r.path.as_str())),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        OutputMode::Table => history_report::print_table_fixes(&rows[..shown], rows.len()),
    }
    Ok(())
}

#[cfg(test)]
#[path = "history_test.rs"]
mod tests;
