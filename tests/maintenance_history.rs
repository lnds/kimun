//! CLI tests for `km churn --velocity`, `km churn --fixes` and `km xray`:
//! the built binary on isolated repositories with commits at fixed
//! times, asserting windows, labels, formats and errors.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use git2::Repository;

/// Fixed anchor for the window tests: the last commit sits here, so the
/// velocity anchor is deterministic.
const END: i64 = 1_700_000_000;
const DAY: i64 = 86_400;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn repo() -> (tempfile::TempDir, Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test").unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    (dir, repo)
}

/// Write `files` and commit them at `epoch` seconds, like the in-crate
/// history fixtures. Returns the new commit id.
fn commit_at(repo: &Repository, files: &[(&str, &str)], message: &str, epoch: i64) -> git2::Oid {
    let sig = git2::Signature::new("Test", "test@test.com", &git2::Time::new(epoch, 0)).unwrap();
    let mut index = repo.index().unwrap();
    for (path, content) in files {
        let full = repo.workdir().unwrap().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, content).unwrap();
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &parents)
        .unwrap()
}

/// Commit the staged index as a child of `parent` without moving HEAD:
/// for building a side branch that is merged later.
fn commit_staged_as(
    repo: &Repository,
    parent: &git2::Commit,
    message: &str,
    epoch: i64,
) -> git2::Oid {
    let sig = git2::Signature::new("Test", "test@test.com", &git2::Time::new(epoch, 0)).unwrap();
    let mut index = repo.index().unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    repo.commit(None, &sig, &sig, message, &tree, &[parent])
        .unwrap()
}

/// Rename `from` to `to` in one commit, content unchanged.
fn move_at(repo: &Repository, from: &str, to: &str, epoch: i64) {
    let root = repo.workdir().unwrap();
    fs::create_dir_all(root.join(to).parent().unwrap()).unwrap();
    fs::rename(root.join(from), root.join(to)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(from)).unwrap();
    index.write().unwrap();
    let content = fs::read_to_string(root.join(to)).unwrap();
    commit_at(repo, &[(to, &content)], "move", epoch);
}

fn km(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_km"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(out)).unwrap()
}

fn json_rows(out: &Output) -> Vec<serde_json::Value> {
    json(out).as_array().unwrap().clone()
}

fn row<'a>(rows: &'a [serde_json::Value], path: &str) -> &'a serde_json::Value {
    rows.iter()
        .find(|r| r["path"] == path)
        .unwrap_or_else(|| panic!("no row for {path}: {rows:?}"))
}

// ── churn --velocity ────────────────────────────────────────────────────────

/// A history around `END`, commits in chronological order: `a.py` heats
/// up, `b.py` cools, `c.py` is older than the window, `vendor/v.py` is
/// filtered, `old.py` is renamed to `new.py` with one edit after.
fn velocity_repo() -> (tempfile::TempDir, Repository) {
    let (dir, repo) = repo();
    let edit = |path: &str, source: &str, days| {
        commit_at(&repo, &[(path, source)], "edit", END - days * DAY);
    };
    edit("src/c.py", "c = 1\n", 20); // before window
    edit("src/a.py", "a = 1\n", 14); // begin: excluded
    edit("src/old.py", "o = 1\n", 12); // previous
    edit("src/a.py", "a = 2\n", 10); // previous
    edit("src/b.py", "b = 1\n", 10);
    edit("src/b.py", "b = 2\n", 9); // previous
    move_at(&repo, "src/old.py", "src/new.py", END - 5 * DAY); // pure move: no change
    edit("vendor/v.py", "v = 1\n", 3);
    edit("src/a.py", "a = 3\n", 3); // recent
    edit("src/new.py", "o = 2\n", 2); // recent
    edit("src/a.py", "a = 4\n", 0); // recent, the anchor
    (dir, repo)
}

#[test]
fn velocity_windows_and_rename_following() {
    let (dir, _repo) = velocity_repo();
    let out = km(
        dir.path(),
        &["churn", "--velocity", "7", "--format", "json"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);

    // a.py: the END-14d commit is at `begin`, excluded; END-10d previous,
    // END-3d and END recent.
    let a = row(&rows, "src/a.py");
    assert_eq!(a["previous"], 1);
    assert_eq!(a["recent"], 2);
    assert_eq!(a["days"], 7);
    assert_eq!(a["anchor"], END);
    assert_eq!(a["delta_per_week"], 1.0);

    // b.py cools: two previous touches, none recent.
    let b = row(&rows, "src/b.py");
    assert_eq!(b["previous"], 2);
    assert_eq!(b["recent"], 0);
    assert_eq!(b["delta_per_week"], -2.0);

    // The rename keeps the pre-move commit for the new name; the pure
    // move itself counts for nothing.
    let new = row(&rows, "src/new.py");
    assert_eq!(new["previous"], 1);
    assert_eq!(new["recent"], 1);
    assert!(rows.iter().all(|r| r["path"] != "src/old.py"));

    // c.py only changed before the window: no row.
    assert!(rows.iter().all(|r| r["path"] != "src/c.py"));

    // Sorted by signed difference, then path: a (+1) first, b (-2) last.
    assert_eq!(rows[0]["path"], "src/a.py");
    assert_eq!(rows.last().unwrap()["path"], "src/b.py");
}

#[test]
fn velocity_respects_exclusions_and_top() {
    let (dir, _repo) = velocity_repo();
    let out = km(
        dir.path(),
        &[
            "churn",
            "--velocity",
            "7",
            "--format",
            "json",
            "--exclude-dir",
            "vendor",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert!(rows.iter().all(|r| r["path"] != "vendor/v.py"));
    assert!(rows.iter().any(|r| r["path"] == "src/a.py"));

    // Without the exclusion the vendor file shows.
    let out = km(
        dir.path(),
        &["churn", "--velocity", "7", "--format", "json"],
    );
    assert!(json_rows(&out).iter().any(|r| r["path"] == "vendor/v.py"));

    // --top truncates the JSON list.
    let out = km(
        dir.path(),
        &["churn", "--velocity", "7", "--format", "json", "--top", "1"],
    );
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["path"], "src/a.py");
}

#[test]
fn velocity_keeps_fractional_deltas() {
    // One recent touch, none before: delta = 1 × 7 / 21 days, kept whole
    // in JSON rather than rounded for display.
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/a.py", "a = 1\n")], "add a", END);
    let out = km(
        dir.path(),
        &["churn", "--velocity", "21", "--format", "json"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["delta_per_week"].as_f64().unwrap(), 7.0 / 21.0);
    assert_ne!(rows[0]["delta_per_week"].as_f64().unwrap(), 0.33);
}

#[test]
fn velocity_table_and_compact_formats() {
    let (dir, _repo) = velocity_repo();
    let out = km(dir.path(), &["churn", "--velocity", "7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let table = stdout(&out);
    assert!(table.contains("Churn Velocity"), "{table}");
    assert!(table.contains("Delta/wk"), "{table}");
    assert!(table.contains("src/a.py"), "{table}");

    let out = km(
        dir.path(),
        &["churn", "--velocity", "7", "--format", "short"],
    );
    assert!(stdout(&out).starts_with("churn velocity days:7 top:src/a.py"));

    let out = km(
        dir.path(),
        &["churn", "--velocity", "7", "--format", "terse"],
    );
    assert_eq!(stdout(&out).trim(), "src/a.py");
}

#[test]
fn churn_top_zero_reports_the_count() {
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/f.py", "x = 1\n")], "fix: one", END - 5 * DAY);
    commit_at(&repo, &[("src/f.py", "x = 2\n")], "feat: two", END);

    // Rows exist, so --top 0 says how many there are instead of claiming
    // the windows or the labels are empty.
    for args in [
        vec!["churn", "--velocity", "7", "--top", "0"],
        vec!["churn", "--fixes", "--top", "0"],
    ] {
        let out = km(dir.path(), &args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        let table = stdout(&out);
        assert!(table.contains("0 of 1 files shown"), "{args:?}: {table}");
        assert!(!table.contains("No commits"), "{args:?}: {table}");
        assert!(!table.contains("No fix-labelled"), "{args:?}: {table}");
    }
}

#[test]
fn churn_mode_conflicts_and_bad_values() {
    let (dir, _repo) = velocity_repo();
    for args in [
        vec!["churn", "--velocity", "7", "--fixes"],
        vec!["churn", "--velocity", "7", "--sort-by", "commits"],
        vec!["churn", "--velocity", "7", "--since", "6m"],
        vec!["churn", "--fixes", "--sort-by", "rate"],
        vec!["churn", "--velocity", "0"],
        vec!["churn", "--velocity", "abc"],
    ] {
        let out = km(dir.path(), &args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
    }
}

// ── churn --fixes ───────────────────────────────────────────────────────────

#[test]
fn fixes_counts_labels_and_ids() {
    let (dir, repo) = repo();
    let f = "src/f.py";
    let cases: [(&str, i64); 8] = [
        ("fix: first", END - 10 * DAY),
        ("FIX(core)!: second", END - 9 * DAY),
        ("fix the crash", END - 8 * DAY),
        ("docs: fix the docs", END - 7 * DAY),
        ("Revert \"fix: bad\"", END - 6 * DAY),
        ("fixture: setup", END - 5 * DAY),
        ("feat: add", END - 4 * DAY),
        ("refactor", END - 3 * DAY),
    ];
    let mut commits = Vec::new();
    for (i, (subject, epoch)) in cases.iter().enumerate() {
        let content = format!("x = {i}\n");
        let oid = commit_at(&repo, &[(f, &content)], subject, *epoch);
        commits.push((subject, oid.to_string()));
    }
    // A fix word only in the commit body does not count: the classifier
    // reads the subject line alone.
    commit_at(
        &repo,
        &[(f, "x = 99\n")],
        "refactor again\n\nfix: only in the body\n",
        END - 2 * DAY,
    );

    let out = km(dir.path(), &["churn", "--fixes", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row["path"], f);
    assert_eq!(row["commits"], 9);
    assert_eq!(row["fix_commits"], 3);
    assert_eq!(row["fix_share"].as_f64().unwrap(), 1.0 / 3.0);
    let fix_ids: Vec<&str> = row["fix_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(fix_ids.len(), 3);
    assert!(fix_ids.iter().all(|id| id.len() == 40));
    // Newest first: the END-8d fix leads, the END-10d one trails.
    assert_eq!(fix_ids[0], commits[2].1);
    assert_eq!(fix_ids[2], commits[0].1);

    let out = km(dir.path(), &["churn", "--fixes"]);
    let table = stdout(&out);
    assert!(table.contains("Fix-Labelled Commits"), "{table}");
    assert!(table.contains("not a defect"), "{table}");
    assert!(table.contains(f), "{table}");

    let out = km(dir.path(), &["churn", "--fixes", "--format", "short"]);
    assert!(stdout(&out).starts_with("churn fixes top:src/f.py commits:9 fix_commits:3"));
    let out = km(dir.path(), &["churn", "--fixes", "--format", "terse"]);
    assert_eq!(stdout(&out).trim(), f);
}

#[test]
fn fixes_follows_renames() {
    let (dir, repo) = repo();
    commit_at(&repo, &[("f.py", "x = 1\n")], "fix: one", END - 10 * DAY);
    move_at(&repo, "f.py", "g.py", END - 5 * DAY);
    commit_at(&repo, &[("g.py", "x = 2\n")], "fix: two", END - 2 * DAY);
    commit_at(&repo, &[("g.py", "x = 3\n")], "feat: three", END - DAY);

    // The pre-move fix counts under the new name; the pure move does not.
    let out = km(dir.path(), &["churn", "--fixes", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["path"], "g.py");
    assert_eq!(rows[0]["commits"], 3);
    assert_eq!(rows[0]["fix_commits"], 2);
    assert_eq!(rows[0]["fix_ids"].as_array().unwrap().len(), 2);
}

#[test]
fn fixes_since_and_empty() {
    // --since is relative to the real clock, so these commits are too.
    let t = now();
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/f.py", "x = 1\n")], "fix: old", t - 30 * DAY);
    commit_at(&repo, &[("src/f.py", "x = 2\n")], "feat: new", t - 2 * DAY);
    commit_at(
        &repo,
        &[("src/g.py", "y = 1\n")],
        "fix: recent",
        t - 2 * DAY,
    );

    // --since keeps only the commits inside it: f.py's fix is too old, so
    // only g.py has a fix-labelled commit.
    let out = km(
        dir.path(),
        &["churn", "--fixes", "--since", "7d", "--format", "json"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["path"], "src/g.py");
    assert_eq!(rows[0]["fix_commits"], 1);

    // A window with no fix labels prints an empty report, not an error.
    // `d` is the smallest --since unit, so 2-day-old commits are out.
    let out = km(
        dir.path(),
        &["churn", "--fixes", "--since", "1d", "--format", "json"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(json_rows(&out).is_empty());
}

// ── km xray ─────────────────────────────────────────────────────────────────

const HOT: &str = "def hot(x):\n    total = 0\n    for i in range(x):\n        if i % 2:\n            total += i\n        else:\n            total -= 1\n    return total\n";
const COLD: &str = "\n\ndef cold(x):\n    return x * 2\n";
const FILE: &str = "def hot(x):\n    total = 0\n    for i in range(x):\n        if i % 2:\n            total += i\n        else:\n            total -= 1\n    return total\n\n\ndef cold(x):\n    return x * 2\n";

/// `hot` edited twice (two hunks in one commit, then a later commit),
/// `cold` only born. Times are relative to now so `--since` can cut them.
fn xray_repo() -> (tempfile::TempDir, Repository) {
    let t = now();
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/app.py", FILE)], "add app", t - 30 * DAY);
    // Two edits inside hot in one commit: two hunks, one commit.
    let hot2 = HOT
        .replace("total += i", "total += i + 1")
        .replace("total -= 1", "total -= 2");
    commit_at(
        &repo,
        &[("src/app.py", &format!("{hot2}{COLD}"))],
        "edit hot twice",
        t - 20 * DAY,
    );
    // Lines inserted between the functions: cold's content moves, its
    // history must not gain a commit.
    let shifted = format!("{hot2}\n\n# a spacer\n# another\n{COLD}");
    commit_at(
        &repo,
        &[("src/app.py", &shifted)],
        "add spacers",
        t - 10 * DAY,
    );
    // One more hot edit inside the 15-day window.
    let hot3 = hot2.replacen("total -= 2", "total -= 3", 1);
    commit_at(
        &repo,
        &[(
            "src/app.py",
            &format!("{hot3}\n\n# a spacer\n# another\n{COLD}"),
        )],
        "edit hot again",
        t - DAY,
    );
    (dir, repo)
}

#[test]
fn xray_counts_only_the_edited_function() {
    let (dir, _repo) = xray_repo();
    let out = km(dir.path(), &["xray", "src/app.py", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 2);

    let hot = rows
        .iter()
        .find(|r| r["function"] == "hot")
        .expect("hot row");
    let cold = rows
        .iter()
        .find(|r| r["function"] == "cold")
        .expect("cold row");
    // Birth + two commits touching its lines; the two-hunk commit counts
    // once and the spacer commit touches neither function.
    assert_eq!(hot["commits"], 3);
    assert!(hot["score"].as_u64().unwrap() > 0);
    assert_eq!(hot["start_line"], 1);
    assert_eq!(hot["end_line"], 8);
    // The spacer commit touched neither function's lines.
    assert_eq!(cold["commits"], 1, "only its birth commit");
    assert_eq!(cold["score"], 0);
    for r in &rows {
        assert_eq!(r["path"], "src/app.py");
    }
    // Sorted by score: hot first.
    assert_eq!(rows[0]["function"], "hot");
}

#[test]
fn xray_table_short_terse_and_top() {
    let (dir, _repo) = xray_repo();
    let out = km(dir.path(), &["xray", "src/app.py"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let table = stdout(&out);
    assert!(table.contains("X-Ray"), "{table}");
    assert!(table.contains("hot"), "{table}");
    assert!(table.contains("cold"), "{table}");

    let out = km(dir.path(), &["xray", "src/app.py", "--format", "short"]);
    assert!(stdout(&out).starts_with("xray file:src/app.py functions:2 top:hot"));

    let out = km(dir.path(), &["xray", "src/app.py", "--format", "terse"]);
    assert_eq!(stdout(&out).trim(), "hot");

    let out = km(
        dir.path(),
        &["xray", "src/app.py", "--format", "json", "--top", "1"],
    );
    assert_eq!(json_rows(&out).len(), 1);

    // --top 0 shows the header and says so, not "no functions found".
    let out = km(dir.path(), &["xray", "src/app.py", "--top", "0"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let table = stdout(&out);
    assert!(table.contains("0 of 2 functions shown"), "{table}");
    assert!(!table.contains("No functions found"), "{table}");
}

#[test]
fn xray_since_filters_old_commits() {
    let (dir, _repo) = xray_repo();
    // Inside 15 days only the spacer (untouched lines) and the last hot
    // edit survive: hot drops to one commit, cold to zero.
    let out = km(
        dir.path(),
        &["xray", "src/app.py", "--format", "json", "--since", "15d"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    let hot = rows
        .iter()
        .find(|r| r["function"] == "hot")
        .expect("hot row");
    assert_eq!(hot["commits"], 1);
    let cold = rows
        .iter()
        .find(|r| r["function"] == "cold")
        .expect("cold row");
    assert_eq!(cold["commits"], 0);
}

#[test]
fn xray_follows_renames() {
    let t = now();
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/app.py", FILE)], "add app", t - 30 * DAY);
    let hot2 = HOT
        .replace("total += i", "total += i + 1")
        .replace("total -= 1", "total -= 2");
    commit_at(
        &repo,
        &[("src/app.py", &format!("{hot2}{COLD}"))],
        "edit hot",
        t - 20 * DAY,
    );
    move_at(&repo, "src/app.py", "src/lib/app.py", t - 5 * DAY);
    let current = fs::read_to_string(dir.path().join("src/lib/app.py")).unwrap();
    let edited = current.replacen("total -= 2", "total -= 3", 1);
    commit_at(
        &repo,
        &[("src/lib/app.py", &edited)],
        "edit hot again",
        t - DAY,
    );

    // Commits before the move still count under the new name.
    let out = km(dir.path(), &["xray", "src/lib/app.py", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    let hot = rows
        .iter()
        .find(|r| r["function"] == "hot")
        .expect("hot row");
    assert_eq!(hot["commits"], 3, "birth + edit + post-rename edit");
    assert_eq!(
        rows.iter().find(|r| r["function"] == "cold").unwrap()["commits"],
        1
    );
}

#[test]
fn xray_skips_merge_commits() {
    let t = now();
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/app.py", FILE)], "add app", t - 30 * DAY);
    let base = repo.head().unwrap().peel_to_commit().unwrap();

    // A side commit edits hot only, staged as a child of base.
    let hot_side = HOT
        .replace("total += i", "total += i + 1")
        .replace("total -= 1", "total -= 2");
    fs::write(dir.path().join("src/app.py"), format!("{hot_side}{COLD}")).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("src/app.py")).unwrap();
    index.write().unwrap();
    let side_oid = commit_staged_as(&repo, &base, "side hot", t - 20 * DAY);

    // Master edits cold only, then merges the side: the merge's diff
    // against its first parent touches hot's lines, but it is a merge.
    let master_version = FILE.replacen("return x * 2", "return x * 3", 1);
    commit_at(
        &repo,
        &[("src/app.py", &master_version)],
        "master cold",
        t - 15 * DAY,
    );
    let master_head = repo.head().unwrap().peel_to_commit().unwrap();
    let side_head = repo.find_commit(side_oid).unwrap();
    let mut merged = repo
        .merge_commits(&master_head, &side_head, None)
        .expect("clean merge");
    let tree_oid = merged.write_tree_to(&repo).unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let sig =
        git2::Signature::new("Test", "test@test.com", &git2::Time::new(t - 10 * DAY, 0)).unwrap();
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "merge side",
        &tree,
        &[&master_head, &side_head],
    )
    .unwrap();

    let out = km(dir.path(), &["xray", "src/app.py", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    let commits_of = |name: &str| {
        rows.iter().find(|r| r["function"] == name).unwrap()["commits"]
            .as_u64()
            .unwrap()
    };
    // hot: birth + the side edit. The merge touched its lines too but is
    // not a change of its own.
    assert_eq!(commits_of("hot"), 2);
    assert_eq!(commits_of("cold"), 2, "birth + the master edit");
}

#[test]
fn xray_uses_head_not_the_dirty_worktree() {
    let (dir, _repo) = xray_repo();
    // Dirty the worktree: xray must still read the HEAD blob.
    let dirty = dir.path().join("src/app.py");
    let mut text = fs::read_to_string(&dirty).unwrap();
    text.push_str("\n\ndef dirty(x):\n    if x:\n        return 1\n    return 0\n");
    fs::write(&dirty, text).unwrap();

    let out = km(dir.path(), &["xray", "src/app.py", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows.len(), 2, "the uncommitted function is not seen");
    assert!(rows.iter().all(|r| r["function"] != "dirty"));
}

#[test]
fn xray_rejects_untracked_and_missing() {
    let (dir, repo) = repo();
    commit_at(&repo, &[("src/app.py", FILE)], "add app", now() - DAY);
    fs::write(dir.path().join("new.py"), "x = 1\n").unwrap();

    let out = km(dir.path(), &["xray", "new.py"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("not a file tracked at HEAD"),
        "{}",
        stderr(&out)
    );

    let out = km(dir.path(), &["xray", "nope.py"]);
    assert!(!out.status.success());

    // A committed prose file has no analysable functions: a useful error.
    commit_at(
        &repo,
        &[("notes.txt", "just some notes\n")],
        "add notes",
        now() - DAY,
    );
    let out = km(dir.path(), &["xray", "notes.txt"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("notes.txt"), "{}", stderr(&out));
}

#[test]
fn xray_file_with_spaces() {
    let (dir, repo) = repo();
    commit_at(&repo, &[("my dir/app.py", FILE)], "add app", now() - DAY);
    let out = km(dir.path(), &["xray", "my dir/app.py", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let rows = json_rows(&out);
    assert_eq!(rows[0]["path"], "my dir/app.py");
    assert_eq!(rows.len(), 2);
}
