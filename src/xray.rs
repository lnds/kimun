//! `km xray FILE`: function-level hotspots of a single file.
//!
//! The file is read as its HEAD blob — never the worktree, so dirty
//! offsets cannot mix with committed history — and its functions are
//! found by cognitive-complexity detection. For each function one
//! `git log -L start,end:file HEAD` process counts the commits that
//! touched its lines; the score is commits × complexity, as in
//! `km hotspots`. The commit that added a function counts for it, so a
//! function nobody edited since shows its birth commit alone; its score
//! is zero only when that commit falls outside `--since` or its
//! complexity is zero — cold code is still told from hot.
//!
//! Costs one git process per function. Renames, moves and heavy rewrites
//! make the line history approximate: `-L` follows the lines it can.

use std::collections::HashSet;
use std::error::Error;
use std::io::Cursor;
use std::path::Path;
use std::process::Command;

use serde::Serialize;

use crate::code_view::CodeView;
use crate::lang::counter::{classify_reader, is_binary_reader, without_bom};
use crate::lang::language;
use crate::options::OutputMode;
use crate::report_helpers;
use crate::util::parse_since;

const SHALLOW_WARNING: &str = "warning: shallow clone: the line history stops at the commits fetched, \
so commit counts read from it are short (git fetch --unshallow)";

/// One function of the file with its change count and hotspot score.
#[derive(Serialize)]
struct FunctionXray {
    path: String,
    #[serde(rename = "function")]
    name: String,
    start_line: usize,
    end_line: usize,
    complexity: usize,
    commits: usize,
    score: usize,
}

/// The commit a `--format=%H %ct` line names: its hash and commit time,
/// when the line has that shape. With `--no-patch` every output line is
/// such a record.
fn parse_header(line: &str) -> Option<(String, i64)> {
    let hex40 = |s: &str| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let (sha, time) = line.split_once(' ')?;
    if !hex40(sha) || !time.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((sha.to_string(), time.parse().ok()?))
}

/// The commits `git log -L` reports for one function's lines, filtered
/// to non-merge commits at or after `since`.
fn line_history(
    root: &Path,
    relative: &str,
    start: usize,
    end: usize,
    head: &git2::Oid,
    since: Option<i64>,
) -> Result<HashSet<String>, Box<dyn Error>> {
    let range = format!("{start},{end}:{relative}");
    let output = Command::new("git")
        .current_dir(root)
        .args([
            "--no-pager",
            "log",
            "--no-patch",
            "--no-color",
            "--no-notes",
            "--no-show-signature",
            "--no-merges",
            "--no-ext-diff",
            "--no-textconv",
            "--format=%H %ct",
            "-L",
            &range,
            &head.to_string(),
        ])
        .output()
        .map_err(|e| format!("cannot run git log -L: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git log -L {range} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }

    // `--no-patch` leaves only the format lines, one per commit; anything
    // else is an error, not a line to skip.
    let mut commits = HashSet::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((sha, time)) = parse_header(line) else {
            return Err(format!("unexpected git log -L output for {range}: {line:?}").into());
        };
        if since.is_some_and(|ts| time < ts) {
            continue;
        }
        commits.insert(sha);
    }
    Ok(commits)
}

/// Analyse `path` — a file tracked at HEAD — and print its functions'
/// change hotspots.
pub fn run(
    path: &Path,
    output: OutputMode,
    top: Option<usize>,
    since: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{} is a symlink", path.display()).into());
    }
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()).into());
    }
    let file = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;

    let repo = git2::Repository::discover(
        file.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .map_err(|e| format!("not a git repository (or any parent): {e}"))?;
    let workdir = repo
        .workdir()
        .ok_or("bare repositories are not supported")?
        .canonicalize()
        .map_err(|e| format!("cannot resolve the repository root: {e}"))?;
    let relative_path = file
        .strip_prefix(&workdir)
        .map_err(|_| format!("{} is not inside the repository", file.display()))?;
    let relative = relative_path
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 path in repository: {}", relative_path.display()))?;
    // Git pathspecs use `/` on every system; only Windows treats `\` as
    // a separator, so a Unix name may keep a literal backslash.
    let relative_slash = if cfg!(windows) {
        relative.replace('\\', "/")
    } else {
        relative.to_string()
    };

    let head = repo
        .head()
        .and_then(|head| head.peel_to_commit())
        .map_err(|e| format!("cannot read the HEAD commit: {e}"))?;
    let entry = head
        .tree()
        .and_then(|tree| tree.get_path(Path::new(&relative_slash)))
        .map_err(|_| format!("{} is not a file tracked at HEAD", file.display()))?;
    if entry.filemode() == git2::FileMode::Link as i32 {
        return Err(format!("{} is a symlink at HEAD", file.display()).into());
    }
    let blob = repo
        .find_blob(entry.id())
        .map_err(|_| format!("{} is not a file tracked at HEAD", file.display()))?;

    if repo.is_shallow() {
        eprintln!("{SHALLOW_WARNING}");
    }

    let spec = language::detect(&file)
        .ok_or_else(|| format!("cannot detect the language of {}", file.display()))?;
    let bytes = blob.content();
    if is_binary_reader(&mut Cursor::new(bytes))? {
        return Err(format!("{} is a binary file", file.display()).into());
    }
    // The same view the worktree analysis reads: BOM dropped, CRLF
    // normalised, lines classified.
    let content = String::from_utf8_lossy(without_bom(bytes));
    let normalized = content.replace("\r\n", "\n");
    let lines: Vec<String> = normalized.lines().map(String::from).collect();
    let kinds = classify_reader(normalized.as_bytes(), spec);
    let Some(analysis) = crate::cogcom::analyze_view(&CodeView::of(&lines, &kinds, spec)) else {
        return Err(format!(
            "{}: no analysable functions (unsupported language or no code)",
            file.display()
        )
        .into());
    };

    let since_ts = since.map(parse_since).transpose()?;
    let mut rows = Vec::new();
    for function in analysis.functions.iter().filter(|f| f.name != "<file>") {
        let commits = line_history(
            &workdir,
            &relative_slash,
            function.start_line,
            function.end_line,
            &head.id(),
            since_ts,
        )?;
        let count = commits.len();
        rows.push(FunctionXray {
            path: relative_slash.clone(),
            score: count * function.complexity,
            name: function.name.clone(),
            start_line: function.start_line,
            end_line: function.end_line,
            complexity: function.complexity,
            commits: count,
        });
    }
    rows.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.commits.cmp(&a.commits))
            .then_with(|| a.start_line.cmp(&b.start_line))
    });

    let shown = report_helpers::shown_count(output, top, rows.len());

    match output {
        OutputMode::Json => report_helpers::print_json_stdout(&&rows[..shown])?,
        OutputMode::Short => print_short(&rows, &relative_slash),
        OutputMode::Terse => println!("{}", rows.first().map_or("-", |r| r.name.as_str())),
        OutputMode::Github | OutputMode::Codeclimate => {
            return Err(crate::options::ERR_CI_FORMAT_ONLY.into());
        }
        OutputMode::Table => print_table(&rows[..shown], &relative_slash, rows.len()),
    }
    Ok(())
}

/// `xray file:path functions:N top:name score:S commits:C`.
fn print_short(rows: &[FunctionXray], path: &str) {
    match rows.first() {
        Some(top) => println!(
            "xray file:{path} functions:{} top:{} score:{} commits:{}",
            rows.len(),
            top.name,
            top.score,
            top.commits
        ),
        None => println!("xray file:{path} functions:0 top:- score:0 commits:0"),
    }
}

/// The functions ranked by score: name, line range, complexity, commits
/// and score, with unchanged functions kept at their birth commit.
fn print_table(rows: &[FunctionXray], path: &str, total: usize) {
    if total == 0 {
        println!("No functions found in {path}.");
        return;
    }
    println!("X-Ray — function hotspots of {path}");
    println!("Score = commits × cognitive complexity, from git line history at HEAD");
    let col_name =
        report_helpers::max_path_width(rows.iter().map(|r| Path::new(r.name.as_str())), 8);
    let sep_width = col_name + 42;
    let separator = report_helpers::separator(sep_width);
    println!("{separator}");
    println!(
        " {:<col_name$}  {:>9} {:>11} {:>9} {:>5}",
        "Function", "Lines", "Complexity", "Commits", "Score",
    );
    println!("{separator}");
    if rows.is_empty() {
        println!("  0 of {total} functions shown");
    }
    for row in rows {
        println!(
            " {:<col_name$}  {:>9} {:>11} {:>9} {:>5}",
            row.name,
            format!("{}-{}", row.start_line, row.end_line),
            row.complexity,
            row.commits,
            row.score,
        );
    }
    println!("{separator}");
}

#[cfg(test)]
#[path = "xray_test.rs"]
mod tests;
