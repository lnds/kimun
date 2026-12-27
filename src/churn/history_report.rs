//! Report formatters for `km churn --velocity` and `km churn --fixes`.

use std::path::Path;

use chrono::{DateTime, Utc};

use super::history::{FixRow, VelocityRow};
use crate::report_helpers;

fn format_date(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Rows exist but `--top 0` hid them all: the count, not "nothing found".
fn empty_note(total: usize, none: &str) {
    if total == 0 {
        println!("{none}");
    } else {
        println!("0 of {total} files shown");
    }
}

/// The top file's path, or `-` when there is none.
pub fn print_terse(top: Option<&str>) {
    println!("{}", top.unwrap_or("-"));
}

/// Serialize the velocity rows as pretty-printed JSON.
pub fn print_json_velocity(rows: &[VelocityRow]) -> Result<(), Box<dyn std::error::Error>> {
    report_helpers::print_json_stdout(&rows)
}

/// Serialize the fix rows as pretty-printed JSON.
pub fn print_json_fixes(rows: &[FixRow]) -> Result<(), Box<dyn std::error::Error>> {
    report_helpers::print_json_stdout(&rows)
}

/// Print the velocity table: the file, its touches in each window and
/// the signed weekly delta, with the windows and anchor labelled.
pub fn print_table_velocity(
    rows: &[VelocityRow],
    total: usize,
    days: u32,
    begin: i64,
    split: i64,
    end: i64,
) {
    if rows.is_empty() {
        empty_note(total, "No commits in the velocity windows.");
        return;
    }
    println!(
        "Churn Velocity — commits per file, last {days} days vs the {days} before, anchored at HEAD"
    );
    println!(
        "Anchor {} (HEAD commit time) — previous {} → {}, recent {} → {}",
        format_date(end),
        format_date(begin),
        format_date(split),
        format_date(split),
        format_date(end),
    );
    let col_path = report_helpers::path_column(rows.iter().map(|r| Path::new(&r.path)), rows.len());
    let sep_width = col_path + 30;
    let separator = report_helpers::separator(sep_width);
    println!("{separator}");
    println!(
        " {:<col_path$}  {:>9} {:>9} {:>9}",
        "File", "Previous", "Recent", "Delta/wk",
    );
    println!("{separator}");
    for row in rows {
        println!(
            " {:<col_path$}  {:>9} {:>9} {:>+9.2}",
            row.path, row.previous, row.recent, row.delta_per_week,
        );
    }
    println!("{separator}");
}

/// `churn velocity days:N top:path recent:R previous:P delta_per_week:D`.
pub fn print_short_velocity(rows: &[VelocityRow], days: u32) {
    match rows.first() {
        Some(top) => println!(
            "churn velocity days:{days} top:{} recent:{} previous:{} delta_per_week:{:.2}",
            top.path, top.recent, top.previous, top.delta_per_week
        ),
        None => {
            println!("churn velocity days:{days} top:- recent:0 previous:0 delta_per_week:0.00")
        }
    }
}

/// Print the fix table: every commit that touched the file, the
/// fix-labelled ones, their share and the latest fix commit.
pub fn print_table_fixes(rows: &[FixRow], total: usize) {
    if rows.is_empty() {
        empty_note(total, "No fix-labelled commits found.");
        return;
    }
    println!("Fix-Labelled Commits — subjects starting with a fix prefix; a label is not a defect");
    let col_path = report_helpers::path_column(rows.iter().map(|r| Path::new(&r.path)), rows.len());
    let sep_width = col_path + 36;
    let separator = report_helpers::separator(sep_width);
    println!("{separator}");
    println!(
        " {:<col_path$}  {:>7} {:>10} {:>6} {:>10}",
        "File", "Commits", "Fix", "Share", "Latest fix",
    );
    println!("{separator}");
    for row in rows {
        let latest = row
            .fix_ids
            .first()
            .map(|id| id.get(..7).unwrap_or(id).to_string())
            .unwrap_or_else(|| "-".to_string());
        println!(
            " {:<col_path$}  {:>7} {:>10} {:>5.0}% {:>10}",
            row.path,
            row.commits,
            row.fix_commits,
            row.fix_share * 100.0,
            latest,
        );
    }
    println!("{separator}");
}

/// `churn fixes top:path commits:C fix_commits:F fix_share:S`.
pub fn print_short_fixes(rows: &[FixRow]) {
    match rows.first() {
        Some(top) => println!(
            "churn fixes top:{} commits:{} fix_commits:{} fix_share:{}",
            top.path, top.commits, top.fix_commits, top.fix_share
        ),
        None => println!("churn fixes top:- commits:0 fix_commits:0 fix_share:0"),
    }
}

#[cfg(test)]
#[path = "history_report_test.rs"]
mod tests;
