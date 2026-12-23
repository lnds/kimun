use super::submodule_fixture::{
    absent_commit, add_submodule, bump_submodule, commit_gitlink, superproject,
};
use super::*;
use std::fs;

fn is_git_repo(path: &Path) -> bool {
    Repository::discover(path).is_ok()
}

fn create_test_repo() -> (tempfile::TempDir, Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    // Configure identity for commits
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test").unwrap();
    config.set_str("user.email", "test@test.com").unwrap();

    (dir, repo)
}

fn make_commit_at(
    repo: &Repository,
    files: &[(&str, &str)],
    message: &str,
    epoch: i64,
) -> git2::Oid {
    let sig = git2::Signature::new("Test", "test@test.com", &git2::Time::new(epoch, 0)).unwrap();
    let mut index = repo.index().unwrap();

    for (path, content) in files {
        let full_path = repo.workdir().unwrap().join(path);
        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full_path, content).unwrap();
        index.add_path(Path::new(path)).unwrap();
    }

    index.write().unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();

    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();

    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &parents)
        .unwrap()
}

fn make_commit(repo: &Repository, files: &[(&str, &str)], message: &str) -> git2::Oid {
    make_commit_at(repo, files, message, 1_700_000_000)
}

#[test]
fn test_open_repo() {
    let (dir, _repo) = create_test_repo();
    let git_repo = GitRepo::open(dir.path());
    assert!(git_repo.is_ok());
    assert!(is_git_repo(dir.path()));
}

#[test]
fn test_open_not_repo() {
    let dir = tempfile::tempdir().unwrap();
    // Don't init git — just a plain directory
    let sub = dir.path().join("not_a_repo");
    fs::create_dir_all(&sub).unwrap();
    assert!(GitRepo::open(&sub).is_err());
    assert!(!is_git_repo(&sub));
}

#[test]
fn test_file_frequencies() {
    let (dir, repo) = create_test_repo();

    make_commit(&repo, &[("a.rs", "fn a() {}")], "add a");
    make_commit(&repo, &[("b.rs", "fn b() {}")], "add b");
    make_commit(&repo, &[("a.rs", "fn a() { 1 }")], "modify a");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let freqs = git_repo.file_frequencies(None).unwrap();

    assert_eq!(freqs.len(), 2);

    let a = freqs.iter().find(|f| f.path == Path::new("a.rs")).unwrap();
    assert_eq!(a.commits, 2);

    let b = freqs.iter().find(|f| f.path == Path::new("b.rs")).unwrap();
    assert_eq!(b.commits, 1);
}

#[test]
fn test_file_frequencies_since() {
    let (dir, repo) = create_test_repo();

    make_commit_at(&repo, &[("a.rs", "v1")], "first", 1_000_000);
    make_commit_at(&repo, &[("b.rs", "v1")], "second", 2_000_000);

    let git_repo = GitRepo::open(dir.path()).unwrap();
    // Filter: only commits at or after 1_500_000 → only the second commit
    let freqs = git_repo.file_frequencies(Some(1_500_000)).unwrap();

    assert_eq!(freqs.len(), 1);
    assert_eq!(freqs[0].path, Path::new("b.rs"));
}

#[test]
fn test_co_changing_commits() {
    let (dir, repo) = create_test_repo();

    // Single-file commit — should NOT appear
    make_commit(&repo, &[("a.rs", "v1")], "one file");

    // Multi-file commit — should appear
    make_commit(&repo, &[("b.rs", "v1"), ("c.rs", "v1")], "two files");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let co = git_repo.coupling_history(None, 30).unwrap().co_changes;

    assert_eq!(co.len(), 1);
    assert_eq!(co[0].len(), 2);
    assert!(co[0].contains(&PathBuf::from("b.rs")));
    assert!(co[0].contains(&PathBuf::from("c.rs")));
}

#[test]
fn test_blame_single_author() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "line1\nline2\nline3\n")], "add a");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let blames = git_repo.blame_file(Path::new("a.rs")).unwrap();

    assert_eq!(blames.len(), 1, "single author should produce 1 entry");
    assert_eq!(blames[0].email, "test@test.com");
    assert_eq!(blames[0].lines, 3);
}

#[test]
fn test_blame_multiple_authors() {
    let (dir, repo) = create_test_repo();

    // First author commits line1 and line2
    let sig1 = git2::Signature::new(
        "Alice",
        "alice@test.com",
        &git2::Time::new(1_700_000_000, 0),
    )
    .unwrap();
    let mut index = repo.index().unwrap();
    let full_path = repo.workdir().unwrap().join("a.rs");
    fs::write(&full_path, "line1\nline2\n").unwrap();
    index.add_path(Path::new("a.rs")).unwrap();
    index.write().unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    repo.commit(Some("HEAD"), &sig1, &sig1, "alice adds", &tree, &[])
        .unwrap();

    // Second author modifies line1 but keeps line2
    let sig2 =
        git2::Signature::new("Bob", "bob@test.com", &git2::Time::new(1_700_001_000, 0)).unwrap();
    let mut index = repo.index().unwrap();
    fs::write(&full_path, "modified\nline2\n").unwrap();
    index.add_path(Path::new("a.rs")).unwrap();
    index.write().unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(
        Some("HEAD"),
        &sig2,
        &sig2,
        "bob modifies",
        &tree,
        &[&parent],
    )
    .unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let blames = git_repo.blame_file(Path::new("a.rs")).unwrap();

    assert_eq!(blames.len(), 2, "two authors should produce 2 entries");
    let total_lines: usize = blames.iter().map(|b| b.lines).sum();
    assert_eq!(total_lines, 2, "total blamed lines should be 2");
}

#[test]
fn test_blame_nonexistent_file() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "content\n")], "add a");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let result = git_repo.blame_file(Path::new("nonexistent.rs"));
    assert!(result.is_err(), "blame on missing file should fail");
}

#[test]
fn test_recent_authors() {
    let (dir, repo) = create_test_repo();
    make_commit_at(&repo, &[("a.rs", "v1")], "first", 1_000_000);
    make_commit_at(&repo, &[("b.rs", "v1")], "second", 2_000_000);

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let authors = git_repo.recent_authors(Some(1_500_000)).unwrap();
    assert!(
        authors.contains("test@test.com"),
        "should contain author of recent commit"
    );

    let all_authors = git_repo.recent_authors(None).unwrap();
    assert!(!all_authors.is_empty());
}

#[test]
fn test_empty_repo() {
    let (dir, _repo) = create_test_repo();
    let git_repo = GitRepo::open(dir.path()).unwrap();

    // Empty repo has no HEAD, revwalk.push_head() will fail
    let freqs = git_repo.file_frequencies(None);
    assert!(freqs.is_err() || freqs.unwrap().is_empty());

    let co = git_repo.coupling_history(None, 30);
    assert!(co.is_err() || co.unwrap().co_changes.is_empty());
}

fn change_for<'a>(changes: &'a [FileChange], path: &str) -> Option<&'a FileChange> {
    changes.iter().find(|c| c.path == Path::new(path))
}

#[test]
fn changes_since_in_workdir_classifies_changes() {
    let (dir, repo) = create_test_repo();
    let body = "fn body() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    println!(\"{a} {b} {c}\");\n}\n";
    make_commit(
        &repo,
        &[
            ("kept.rs", "fn kept() {}\n"),
            ("edited.rs", "fn edited() {}\n"),
            ("moved.rs", body),
            ("gone.rs", "fn gone() {}\n"),
        ],
        "base",
    );
    let root = dir.path();
    fs::write(root.join("edited.rs"), "fn edited() { let x = 1; }\n").unwrap();
    fs::rename(root.join("moved.rs"), root.join("renamed.rs")).unwrap();
    fs::remove_file(root.join("gone.rs")).unwrap();
    fs::write(root.join("new.rs"), "fn new() {}\n").unwrap();

    let git_repo = GitRepo::open(root).unwrap();
    let changes = git_repo.changes_since_in_workdir("HEAD", false).unwrap();

    assert!(change_for(&changes, "kept.rs").is_none());
    assert!(change_for(&changes, "gone.rs").is_none());
    assert_eq!(
        change_for(&changes, "edited.rs")
            .unwrap()
            .old_path
            .as_deref(),
        Some(Path::new("edited.rs"))
    );
    assert_eq!(
        change_for(&changes, "renamed.rs")
            .unwrap()
            .old_path
            .as_deref(),
        Some(Path::new("moved.rs"))
    );
    assert!(change_for(&changes, "new.rs").unwrap().old_path.is_none());
}

#[test]
fn changes_since_in_workdir_rejects_unknown_ref() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "fn a() {}\n")], "base");
    let git_repo = GitRepo::open(dir.path()).unwrap();
    assert!(
        git_repo
            .changes_since_in_workdir("no-such-ref", false)
            .is_err()
    );
}

#[test]
fn diff_stats_classify_each_kind_of_change() {
    let (dir, repo) = create_test_repo();
    make_commit(
        &repo,
        &[
            ("modified.rs", "one\ntwo\n"),
            ("deleted.rs", "one\ntwo\nthree\n"),
            ("old_name.rs", "a\nb\nc\nd\ne\n"),
        ],
        "base",
    );
    fs::write(dir.path().join("modified.rs"), "one\nTWO\nthree\n").unwrap();
    fs::remove_file(dir.path().join("deleted.rs")).unwrap();
    fs::rename(
        dir.path().join("old_name.rs"),
        dir.path().join("new_name.rs"),
    )
    .unwrap();
    fs::write(dir.path().join("untracked.rs"), "x\ny\n").unwrap();
    fs::write(dir.path().join("image.bin"), [0u8, 159, 146, 150, 0, 1]).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let mut stats = git_repo.diff_stats_since("HEAD").unwrap();
    stats.sort_by(|a, b| a.path.cmp(&b.path));
    let summary: Vec<(&str, ChangeKind, Option<&str>, usize, usize)> = stats
        .iter()
        .map(|s| {
            (
                s.path.to_str().unwrap(),
                s.kind,
                s.old_path.as_deref().and_then(Path::to_str),
                s.added,
                s.deleted,
            )
        })
        .collect();

    assert_eq!(
        summary,
        [
            ("deleted.rs", ChangeKind::Deleted, Some("deleted.rs"), 0, 3),
            ("image.bin", ChangeKind::Added, None, 0, 0),
            (
                "modified.rs",
                ChangeKind::Modified,
                Some("modified.rs"),
                2,
                1
            ),
            (
                "new_name.rs",
                ChangeKind::Renamed,
                Some("old_name.rs"),
                0,
                0
            ),
            ("untracked.rs", ChangeKind::Added, None, 2, 0),
        ]
    );
}

#[test]
fn co_change_history_counts_only_the_targets() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "1"), ("b.rs", "1")], "both");
    make_commit(&repo, &[("a.rs", "2"), ("b.rs", "2"), ("c.rs", "2")], "all");
    make_commit(&repo, &[("a.rs", "3")], "alone");
    make_commit(&repo, &[("b.rs", "4"), ("c.rs", "4")], "others");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let targets: HashSet<PathBuf> = [PathBuf::from("a.rs")].into();
    let history = git_repo
        .co_change_history((None, "HEAD"), None, &targets, 30)
        .unwrap();

    // The commit that touches a.rs alone counts towards its total.
    assert_eq!(history.commits, HashMap::from([(PathBuf::from("a.rs"), 3)]));
    assert_eq!(
        history.shared[Path::new("a.rs")],
        HashMap::from([(PathBuf::from("b.rs"), 2), (PathBuf::from("c.rs"), 1)])
    );
}

#[test]
fn co_change_history_stops_at_the_ref() {
    let (dir, repo) = create_test_repo();
    let base = make_commit(&repo, &[("a.rs", "1"), ("b.rs", "1")], "base");
    make_commit(&repo, &[("a.rs", "2"), ("b.rs", "2")], "after");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let targets: HashSet<PathBuf> = [PathBuf::from("a.rs")].into();
    let history = git_repo
        .co_change_history((Some(&base.to_string()), "HEAD"), None, &targets, 30)
        .unwrap();

    assert_eq!(history.commits[Path::new("a.rs")], 1);
    assert_eq!(history.shared[Path::new("a.rs")][Path::new("b.rs")], 1);
}

#[test]
fn diff_stats_fail_on_an_unknown_ref() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "1")], "base");
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let err = git_repo.diff_stats_since("nope").err().unwrap();
    assert!(err.to_string().contains("cannot resolve ref 'nope'"));
}

#[test]
fn diff_stats_count_no_lines_for_a_modified_binary_file() {
    let (dir, repo) = create_test_repo();
    let path = dir.path().join("image.bin");
    fs::write(&path, [0u8, 1, 2, 3, 0, 255]).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("image.bin")).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test", "test@test.com", &git2::Time::new(1_700_000_000, 0)).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "binary", &tree, &[])
        .unwrap();
    fs::write(&path, [0u8, 9, 9, 9, 0, 255, 7]).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stats = git_repo.diff_stats_since("HEAD").unwrap();

    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0].kind, ChangeKind::Modified);
    assert_eq!((stats[0].added, stats[0].deleted), (0, 0));
}

#[test]
fn renames_are_detected_whatever_the_git_configuration() {
    let (dir, repo) = create_test_repo();
    repo.config()
        .unwrap()
        .set_bool("diff.renames", false)
        .unwrap();
    make_commit(&repo, &[("old_name.rs", "a\nb\nc\nd\ne\n")], "base");
    fs::rename(
        dir.path().join("old_name.rs"),
        dir.path().join("new_name.rs"),
    )
    .unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stats = git_repo.diff_stats_since("HEAD").unwrap();

    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0].kind, ChangeKind::Renamed);
    assert_eq!(stats[0].old_path.as_deref(), Some(Path::new("old_name.rs")));
}

const PATCH_OF_EVERY_KIND: &str = "\
diff --git a/modified.rs b/modified.rs
index 1111111..2222222 100644
--- a/modified.rs
+++ b/modified.rs
@@ -1,2 +1,3 @@
 one
-two
+TWO
+three
diff --git a/added.rs b/added.rs
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/added.rs
@@ -0,0 +1,2 @@
+x
+y
diff --git a/deleted.rs b/deleted.rs
deleted file mode 100644
index 4444444..0000000
--- a/deleted.rs
+++ /dev/null
@@ -1,3 +0,0 @@
-a
-b
-c
diff --git a/old_name.rs b/new_name.rs
similarity index 100%
rename from old_name.rs
rename to new_name.rs
diff --git a/logo.png b/logo.png
index 5555555..6666666 100644
Binary files a/logo.png and b/logo.png differ
";

#[test]
fn patch_stats_classify_each_kind_of_change() {
    let mut stats = patch_stats(PATCH_OF_EVERY_KIND.as_bytes()).unwrap();
    stats.sort_by(|a, b| a.path.cmp(&b.path));
    let summary: Vec<(&str, ChangeKind, Option<&str>, usize, usize)> = stats
        .iter()
        .map(|s| {
            (
                s.path.to_str().unwrap(),
                s.kind,
                s.old_path.as_deref().and_then(Path::to_str),
                s.added,
                s.deleted,
            )
        })
        .collect();

    assert_eq!(
        summary,
        [
            ("added.rs", ChangeKind::Added, None, 2, 0),
            ("deleted.rs", ChangeKind::Deleted, Some("deleted.rs"), 0, 3),
            ("logo.png", ChangeKind::Modified, Some("logo.png"), 0, 0),
            (
                "modified.rs",
                ChangeKind::Modified,
                Some("modified.rs"),
                2,
                1
            ),
            (
                "new_name.rs",
                ChangeKind::Renamed,
                Some("old_name.rs"),
                0,
                0
            ),
        ]
    );
}

#[test]
fn patch_stats_reject_what_is_not_a_patch() {
    let err = patch_stats(b"hello\n").err().unwrap().to_string();
    assert!(err.contains("cannot read the patch"), "{err}");
    assert!(patch_stats(b"").unwrap().is_empty());
}

#[test]
fn diff_stats_between_two_commits() {
    let (dir, repo) = create_test_repo();
    let base = make_commit(
        &repo,
        &[("kept.rs", "one\ntwo\n"), ("moved.rs", "a\nb\nc\nd\ne\n")],
        "base",
    );
    // Move a file and edit another in the next commit.
    fs::rename(dir.path().join("moved.rs"), dir.path().join("renamed.rs")).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("moved.rs")).unwrap();
    index.write().unwrap();
    let tip = make_commit(
        &repo,
        &[("kept.rs", "one\nTWO\n"), ("renamed.rs", "a\nb\nc\nd\ne\n")],
        "tip",
    );
    // What is in the working tree afterwards does not count.
    fs::write(dir.path().join("kept.rs"), "scratch\n").unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let mut stats = git_repo
        .diff_stats_between(&base.to_string(), &tip.to_string())
        .unwrap();
    stats.sort_by(|a, b| a.path.cmp(&b.path));

    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].path, PathBuf::from("kept.rs"));
    assert_eq!((stats[0].added, stats[0].deleted), (1, 1));
    assert_eq!(stats[1].kind, ChangeKind::Renamed);
    assert_eq!(stats[1].old_path.as_deref(), Some(Path::new("moved.rs")));

    // Nothing separates a commit from itself.
    let same = git_repo
        .diff_stats_between(&tip.to_string(), &tip.to_string())
        .unwrap();
    assert!(same.is_empty());
}

#[test]
fn commits_and_their_ancestry() {
    let (dir, repo) = create_test_repo();
    let first = make_commit(&repo, &[("a.rs", "1")], "first").to_string();
    let second = make_commit(&repo, &[("a.rs", "2")], "second").to_string();
    let git_repo = GitRepo::open(dir.path()).unwrap();

    assert!(git_repo.has_commit(&second));
    assert!(git_repo.has_commit("HEAD"));
    assert!(!git_repo.has_commit("0123456789012345678901234567890123456789"));
    assert!(!git_repo.has_commit("no-such-ref"));

    assert_eq!(git_repo.first_parent(&second), Some(first.clone()));
    assert_eq!(git_repo.first_parent(&first), None);
    assert_eq!(git_repo.first_parent("no-such-ref"), None);
}

#[test]
fn files_of_a_tree_are_read_without_checking_it_out() {
    let (dir, repo) = create_test_repo();
    let commit = make_commit(
        &repo,
        &[
            ("Cargo.toml", "root manifest"),
            ("src/main.rs", "fn main() {}"),
            ("crates/a/Cargo.toml", "a manifest"),
            ("target/pkg/Cargo.toml", "built"),
            ("crates/a/target/Cargo.toml", "built too"),
        ],
        "tree",
    );
    // The working tree moves on; the tree of the commit does not.
    fs::write(dir.path().join("Cargo.toml"), "edited").unwrap();
    fs::remove_file(dir.path().join("crates/a/Cargo.toml")).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let is_target = |p: &Path| p.file_name().is_some_and(|n| n == "target");
    let is_manifest = |p: &Path| p.file_name().is_some_and(|n| n == "Cargo.toml");
    let mut files = git_repo
        .files_at(&commit.to_string(), is_target, is_manifest)
        .unwrap();
    files.sort();

    assert_eq!(
        files,
        [
            (PathBuf::from("Cargo.toml"), "root manifest".to_string()),
            (
                PathBuf::from("crates/a/Cargo.toml"),
                "a manifest".to_string()
            ),
        ]
    );

    let at = |path: &str| git_repo.has_file_at(&commit.to_string(), Path::new(path));
    assert!(at("crates/a/Cargo.toml"));
    assert!(at("src/main.rs"));
    assert!(!at("src"));
    assert!(!at("missing.rs"));
    assert!(!git_repo.has_file_at("no-such-ref", Path::new("Cargo.toml")));
    assert!(
        git_repo
            .files_at("no-such-ref", is_target, is_manifest)
            .is_err()
    );
}

#[test]
fn files_of_a_tree_leave_out_what_is_not_text() {
    let (dir, repo) = create_test_repo();
    let path = dir.path().join("data.bin");
    fs::write(&path, [0u8, 159, 146, 150]).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("data.bin")).unwrap();
    index.write().unwrap();
    let commit = make_commit(&repo, &[("notes.txt", "text")], "mixed");

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let files = git_repo
        .files_at(&commit.to_string(), |_| false, |_| true)
        .unwrap();
    assert_eq!(files, [(PathBuf::from("notes.txt"), "text".to_string())]);
}

/// A commit of a code file and a symbolic link to it, as Git stores a
/// link: a blob holding the path, under mode 120000.
fn commit_with_link(repo: &Repository) -> String {
    let code = repo.blob(b"def f():\n    return 1\n").unwrap();
    let link = repo.blob(b"a.py").unwrap();
    let mut tree = repo.treebuilder(None).unwrap();
    tree.insert("a.py", code, i32::from(git2::FileMode::Blob))
        .unwrap();
    tree.insert("b.py", link, i32::from(git2::FileMode::Link))
        .unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    let sig = repo.signature().unwrap();
    let commit = repo.commit(Some("HEAD"), &sig, &sig, "link", &tree, &[]);
    commit.unwrap().to_string()
}

#[test]
fn a_tree_is_written_out_with_its_links_as_a_checkout_writes_them() {
    let (dir, repo) = create_test_repo();
    let commit = commit_with_link(&repo);
    let link_written = |links: bool| {
        repo.config()
            .unwrap()
            .set_bool("core.symlinks", links)
            .unwrap();
        let out = tempfile::tempdir().unwrap();
        let git_repo = GitRepo::open(dir.path()).unwrap();
        git_repo
            .extract_tree_to_dir(&commit, out.path(), false, Path::new(""))
            .unwrap();
        assert!(out.path().join("a.py").is_file());
        fs::read_to_string(out.path().join("b.py")).ok()
    };
    // A link the walk would skip is not written; a file holding the path is
    // what a checkout without links writes, and the walk reads it.
    assert_eq!(link_written(true), None);
    assert_eq!(link_written(false).as_deref(), Some("a.py"));
}

#[test]
fn files_of_a_tree_come_without_a_byte_order_mark() {
    let (dir, repo) = create_test_repo();
    let commit = make_commit(&repo, &[("a.py", "\u{feff}import b\n")], "bom");
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let files = git_repo
        .files_at(&commit.to_string(), |_| false, |_| true)
        .unwrap();
    assert_eq!(files, [(PathBuf::from("a.py"), "import b\n".to_string())]);
}

#[test]
fn diff_stats_tell_which_lines_a_change_touches() {
    let (dir, repo) = create_test_repo();
    let before: String = (1..=10).map(|n| format!("line {n}\n")).collect();
    make_commit(&repo, &[("a.txt", &before)], "base");
    // Edit line 2, delete lines 5 and 6, append two lines.
    let after = "line 1\nLINE 2\nline 3\nline 4\nline 7\nline 8\nline 9\nline 10\nnew 11\nnew 12\n";
    fs::write(dir.path().join("a.txt"), after).unwrap();
    fs::write(dir.path().join("b.txt"), "x\ny\n").unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stats = git_repo.diff_stats_since("HEAD").unwrap();
    let lines = |path: &str| {
        &stats
            .iter()
            .find(|s| s.path == Path::new(path))
            .unwrap()
            .lines
    };

    // Line 5 is the one that now stands where two were deleted.
    assert_eq!(lines("a.txt"), &[2, 5, 9, 10]);
    assert_eq!(lines("b.txt"), &[1, 2]);
}

#[test]
fn patch_stats_tell_which_lines_a_patch_touches() {
    let stats = patch_stats(PATCH_OF_EVERY_KIND.as_bytes()).unwrap();
    let lines = |path: &str| {
        &stats
            .iter()
            .find(|s| s.path == Path::new(path))
            .unwrap()
            .lines
    };
    assert_eq!(lines("modified.rs"), &[2, 3]);
    assert_eq!(lines("added.rs"), &[1, 2]);
    assert_eq!(lines("deleted.rs"), &[1]);
    assert!(lines("new_name.rs").is_empty());
    assert!(lines("logo.png").is_empty());
}

#[test]
fn the_lines_of_a_change_follow_the_text_they_are_looked_up_in() {
    let (dir, repo) = create_test_repo();
    let before = "one\ntwo\nthree\nfour\nfive\n";
    make_commit(&repo, &[("a.txt", before)], "base");
    // Insert two lines after the first one.
    let after = "one\nnew a\nnew b\ntwo\nthree\nfour\nfive\n";
    fs::write(dir.path().join("a.txt"), after).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stat = &git_repo.diff_stats_since("HEAD").unwrap()[0];

    assert_eq!(stat.lines, [2, 3]);
    assert_eq!(stat.old_lines, [2]);
    assert_eq!(
        stat.probe,
        [(2, "new a".to_string()), (3, "new b".to_string())]
    );
    // The text after the change holds the added lines where the change says.
    assert_eq!(stat.lines_in(after), [2, 3]);
    // The text before it does not: the change touches it where it inserts.
    assert_eq!(stat.lines_in(before), [2]);
    assert_eq!(stat.lines_in(""), [2]);
    assert_eq!(stat.before(after), before);
}

#[test]
fn the_text_before_a_change_is_put_back_from_the_text_after_it() {
    let (dir, repo) = create_test_repo();
    let before = "one\ntwo\nthree\nfour\nfive\nsix\n";
    make_commit(&repo, &[("a.txt", before)], "base");
    let after = "zero\none\nthree\nFOUR\nfive\nsix\nseven\n";
    fs::write(dir.path().join("a.txt"), after).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stat = &git_repo.diff_stats_since("HEAD").unwrap()[0];

    assert_eq!(stat.before(after), before);
    assert_eq!(stat.removed_at, [2, 4]);
}

#[test]
fn a_deleted_line_sits_where_it_was_or_where_its_place_went() {
    let (dir, repo) = create_test_repo();
    let before = "one\ntwo\nthree\nfour\nfive\nsix\n";
    make_commit(&repo, &[("a.txt", before)], "base");
    // "zero" comes in at the top, "two" goes, "four" becomes "FOUR".
    let after = "zero\none\nthree\nFOUR\nfive\nsix\nseven\n";
    fs::write(dir.path().join("a.txt"), after).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stat = &git_repo.diff_stats_since("HEAD").unwrap()[0];

    assert_eq!(
        stat.removed_in(after),
        [3, 4],
        "after the change: \"two\" sits where \"three\" follows, \"four\" where \"FOUR\" took its place"
    );
    assert_eq!(
        stat.removed_in(before),
        [2, 4],
        "before the change: each deleted line is where it was"
    );
}

#[test]
fn a_change_that_only_deletes_has_nothing_to_probe() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.txt", "one\ntwo\nthree\n")], "base");
    fs::write(dir.path().join("a.txt"), "one\nthree\n").unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stat = &git_repo.diff_stats_since("HEAD").unwrap()[0];

    assert!(stat.probe.is_empty());
    assert_eq!(stat.removed, ["two"]);
    assert_eq!(stat.old_lines, [2]);
    // With nothing to tell the texts apart, the lines after the change are used.
    assert_eq!(stat.lines_in("one\ntwo\nthree\n"), [2]);
}

#[test]
fn a_deleted_file_keeps_its_text_in_the_lines_removed() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.txt", "one\ntwo\n")], "base");
    fs::remove_file(dir.path().join("a.txt")).unwrap();

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let stat = &git_repo.diff_stats_since("HEAD").unwrap()[0];

    assert_eq!(stat.kind, ChangeKind::Deleted);
    assert_eq!(stat.removed, ["one", "two"]);
}

/// Commit `files` as `name <email>` on top of HEAD.
fn commit_as(repo: &Repository, name: &str, email: &str, files: &[(&str, &str)]) {
    let sig = git2::Signature::new(name, email, &git2::Time::new(1_700_000_000, 0)).unwrap();
    let mut index = repo.index().unwrap();
    for (path, content) in files {
        fs::write(repo.workdir().unwrap().join(path), content).unwrap();
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, "commit", &tree, &parents)
        .unwrap();
}

#[test]
fn identity_is_the_email_without_case_or_the_name() {
    assert_eq!(identity("Ana", "Ana@X.org"), "ana@x.org");
    assert_eq!(identity("Ana", " ana@x.org "), "ana@x.org");
    assert_eq!(identity("Ana", "unknown"), "Ana");
    assert_eq!(identity("Ana", ""), "Ana");
}

#[test]
fn blame_joins_names_that_share_an_email() {
    let (dir, repo) = create_test_repo();
    commit_as(&repo, "Victor Z", "v@x.org", &[("a.rs", "1\n2\n")]);
    commit_as(&repo, "vitaut", "V@x.org", &[("a.rs", "1\n2\n3\n")]);

    let blames = GitRepo::open(dir.path())
        .unwrap()
        .blame_file(Path::new("a.rs"))
        .unwrap();
    assert_eq!(blames.len(), 1);
    assert_eq!(blames[0].lines, 3);
}

#[test]
fn blame_and_recent_authors_read_the_mailmap() {
    let (dir, repo) = create_test_repo();
    commit_as(&repo, "Victor Z", "victor@work.org", &[("a.rs", "1\n2\n")]);
    commit_as(&repo, "vitaut", "vitaut@home.org", &[("a.rs", "1\n2\n3\n")]);
    commit_as(
        &repo,
        "Victor Z",
        "victor@work.org",
        &[(".mailmap", "Victor Z <victor@work.org> <vitaut@home.org>\n")],
    );

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let blames = git_repo.blame_file(Path::new("a.rs")).unwrap();
    assert_eq!(blames.len(), 1, "the mailmap joins both addresses");
    assert_eq!(blames[0].author, "Victor Z");
    assert_eq!(blames[0].identity(), "victor@work.org");

    let authors = git_repo.recent_authors(None).unwrap();
    assert_eq!(authors, HashSet::from(["victor@work.org".to_string()]));
}

/// Commit `files` with `message` on top of HEAD.
fn commit_with(repo: &Repository, message: &str, files: &[(&str, &str)]) -> git2::Oid {
    let sig = git2::Signature::new("Ana", "ana@x.org", &git2::Time::new(1_700_000_000, 0)).unwrap();
    let mut index = repo.index().unwrap();
    for (path, content) in files {
        fs::write(repo.workdir().unwrap().join(path), content).unwrap();
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &parents)
        .unwrap()
}

#[test]
fn co_changes_skip_sweeping_commits() {
    let (dir, repo) = create_test_repo();
    commit_with(&repo, "pair", &[("a.rs", "1"), ("b.rs", "1")]);
    commit_with(
        &repo,
        "sweep",
        &[("a.rs", "2"), ("b.rs", "2"), ("c.rs", "2"), ("d.rs", "2")],
    );
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let co_changes = |max| git_repo.coupling_history(None, max).unwrap().co_changes;
    assert_eq!(co_changes(3).len(), 1);
    assert_eq!(co_changes(4).len(), 2);
}

#[test]
fn co_changes_skip_a_revert_and_the_commit_it_undoes() {
    let (dir, repo) = create_test_repo();
    commit_with(&repo, "kept", &[("a.rs", "1"), ("b.rs", "1")]);
    let fix = commit_with(&repo, "fix", &[("a.rs", "2"), ("b.rs", "2")]);
    commit_with(
        &repo,
        &format!("Revert \"fix\"\n\nThis reverts commit {fix}.\n"),
        &[("a.rs", "1"), ("b.rs", "1")],
    );
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 30).unwrap();
    assert_eq!(history.co_changes.len(), 1);
    assert_eq!(history.commits[Path::new("a.rs")], 1, "the same commits");
}

#[test]
fn file_commits_skip_what_co_changes_skip() {
    let (dir, repo) = create_test_repo();
    commit_with(&repo, "pair", &[("a.rs", "1"), ("b.rs", "1")]);
    commit_with(&repo, "alone", &[("a.rs", "2")]);
    commit_with(
        &repo,
        "sweep",
        &[("a.rs", "3"), ("b.rs", "3"), ("c.rs", "3")],
    );
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 2).unwrap();
    assert_eq!(history.commits[Path::new("a.rs")], 2);
    assert_eq!(history.commits[Path::new("b.rs")], 1);
    assert!(!history.commits.contains_key(Path::new("c.rs")));
}

#[test]
fn a_reverted_revert_leaves_the_first_change_in_effect() {
    let (dir, repo) = create_test_repo();
    commit_with(&repo, "kept", &[("a.rs", "1"), ("b.rs", "1")]);
    let fix = commit_with(&repo, "fix", &[("a.rs", "2"), ("b.rs", "2")]);
    let revert = commit_with(
        &repo,
        &format!("Revert \"fix\"\n\nThis reverts commit {fix}.\n"),
        &[("a.rs", "1"), ("b.rs", "1")],
    );
    commit_with(
        &repo,
        &format!("Reapply \"fix\"\n\nThis reverts commit {revert}.\n"),
        &[("a.rs", "2"), ("b.rs", "2")],
    );
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 30).unwrap();
    assert_eq!(history.co_changes.len(), 2, "kept and fix");
    assert_eq!(history.commits[Path::new("a.rs")], 2);
}

/// Move `from` to `to` in one commit at `epoch`, leaving the content as it is.
fn move_at(repo: &Repository, from: &str, to: &str, epoch: i64) {
    let root = repo.workdir().unwrap();
    fs::rename(root.join(from), root.join(to)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(from)).unwrap();
    index.write().unwrap();
    make_commit_at(
        repo,
        &[(to, &fs::read_to_string(root.join(to)).unwrap())],
        "move",
        epoch,
    );
}

#[test]
fn a_moved_file_keeps_its_history() {
    let (dir, repo) = create_test_repo();
    let body = "fn a() {}\nfn b() {}\nfn c() {}\n";
    make_commit_at(&repo, &[("old.rs", body)], "add", 1_000_000);
    make_commit_at(
        &repo,
        &[("old.rs", &format!("{body}fn d() {{}}\n"))],
        "edit",
        2_000_000,
    );
    move_at(&repo, "old.rs", "new.rs", 3_000_000);

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let freqs = git_repo.file_frequencies(None).unwrap();
    assert_eq!(freqs.len(), 1, "one file, under its name at HEAD");
    assert_eq!(freqs[0].path, Path::new("new.rs"));
    assert_eq!(freqs[0].commits, 2, "a pure move is no change");
    assert_eq!(
        (freqs[0].first_commit, freqs[0].last_commit),
        (1_000_000, 2_000_000)
    );

    let modified = git_repo
        .last_modified_per_file(&[PathBuf::from("new.rs")])
        .unwrap();
    assert_eq!(modified[Path::new("new.rs")], 2_000_000);
}

#[test]
fn a_path_reused_after_a_move_keeps_its_own_history() {
    let (dir, repo) = create_test_repo();
    let body = "fn a() {}\nfn b() {}\nfn c() {}\n";
    make_commit_at(&repo, &[("a.rs", body)], "add", 1_000_000);
    move_at(&repo, "a.rs", "b.rs", 2_000_000);
    make_commit_at(&repo, &[("a.rs", "fn other() {}\n")], "new a", 3_000_000);

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let freqs = git_repo.file_frequencies(None).unwrap();
    let commits = |name: &str| {
        freqs
            .iter()
            .find(|f| f.path == Path::new(name))
            .unwrap()
            .commits
    };
    assert_eq!(commits("a.rs"), 1);
    assert_eq!(commits("b.rs"), 1);
}

#[test]
fn a_shallow_clone_is_told() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "1")], "first");
    make_commit(&repo, &[("a.rs", "2")], "second");
    let git = GitRepo::open(dir.path()).unwrap();
    assert!(!git.is_shallow());

    let clone = tempfile::tempdir().unwrap();
    let status = std::process::Command::new("git")
        .args(["clone", "-q", "--depth", "1"])
        .arg(format!("file://{}", dir.path().display()))
        .arg(clone.path().join("c"))
        .status();
    if status.is_ok_and(|s| s.success()) {
        assert!(GitRepo::open(&clone.path().join("c")).unwrap().is_shallow());
    }
}

#[test]
fn bot_accounts_are_told_apart() {
    let blame = |author: &str, email: &str| BlameInfo {
        author: author.to_string(),
        email: email.to_string(),
        lines: 1,
        last_commit_time: 0,
    };
    assert!(
        blame(
            "dependabot[bot]",
            "49699333+dependabot[bot]@users.noreply.github.com"
        )
        .is_bot()
    );
    assert!(
        blame(
            "ci",
            "41898282+github-actions[bot]@users.noreply.github.com"
        )
        .is_bot()
    );
    assert!(!blame("Ana", "123+ana@users.noreply.github.com").is_bot());
}

#[test]
fn paths_in_history_include_deleted_files() {
    let (dir, repo) = create_test_repo();
    make_commit(&repo, &[("a.rs", "a"), ("old/gone.rs", "g")], "first");
    fs::remove_file(dir.path().join("old/gone.rs")).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("old/gone.rs")).unwrap();
    index.write().unwrap();
    make_commit(&repo, &[("b.rs", "b")], "second");
    let git = GitRepo::open(dir.path()).unwrap();
    let paths = git.paths_in_history().unwrap();
    let expected: HashSet<PathBuf> = ["a.rs", "old/gone.rs", "b.rs"].map(PathBuf::from).into();
    assert_eq!(paths, expected);
}

#[test]
fn commits_by_file_number_the_commits_and_keep_their_times() {
    let (dir, repo) = create_test_repo();
    make_commit_at(
        &repo,
        &[("a.rs", "a"), ("b.rs", "b")],
        "first",
        1_700_000_000,
    );
    make_commit_at(&repo, &[("a.rs", "a2")], "second", 1_700_000_100);
    let git = GitRepo::open(dir.path()).unwrap();
    let commits = git.commits_by_file().unwrap();
    assert_eq!(
        commits[Path::new("a.rs")]
            .iter()
            .map(|(_, t)| *t)
            .collect::<Vec<_>>(),
        [1_700_000_100, 1_700_000_000]
    );
    let first_of_a = commits[Path::new("a.rs")][1].0;
    assert_eq!(commits[Path::new("b.rs")], [(first_of_a, 1_700_000_000)]);
}

// ── submodules ──────────────────────────────────────────────────────────

#[test]
fn a_submodule_at_a_ref_is_written_only_when_submodules_are_read() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "vendor/lib", &[("src/a.rs", "fn a() {}\n")]);
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let written = |submodules: bool| {
        let out = tempfile::tempdir().unwrap();
        let left_out = git_repo
            .extract_tree_to_dir("HEAD", out.path(), submodules, Path::new(""))
            .unwrap();
        assert!(left_out.is_empty());
        assert!(out.path().join("main.rs").is_file());
        fs::read_to_string(out.path().join("vendor/lib/src/a.rs")).ok()
    };
    assert_eq!(written(false), None);
    assert_eq!(written(true).as_deref(), Some("fn a() {}\n"));
}

#[test]
fn a_submodule_is_written_at_the_commit_the_ref_records() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "lib", &[("a.rs", "fn old() {}\n")]);
    bump_submodule(&outer, "lib", &[("a.rs", "fn new() {}\n")]);
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    git_repo
        .extract_tree_to_dir("HEAD~1", out.path(), true, Path::new(""))
        .unwrap();
    assert_eq!(
        fs::read_to_string(out.path().join("lib/a.rs")).unwrap(),
        "fn old() {}\n"
    );
}

#[test]
fn a_submodule_whose_commit_is_missing_is_left_out() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "lib", &[("a.rs", "fn a() {}\n")]);
    commit_gitlink(
        &outer,
        "lib",
        absent_commit(),
        "bump to a commit not fetched",
    );
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let left_out = git_repo
        .extract_tree_to_dir("HEAD", out.path(), true, Path::new(""))
        .unwrap();
    assert_eq!(left_out.len(), 1);
    assert_eq!(left_out[0].path, Path::new("lib"));
    assert!(!out.path().join("lib").exists());
    assert!(out.path().join("main.rs").is_file());
}

#[test]
fn a_submodule_removed_since_the_ref_is_read_from_its_kept_repository() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "lib", &[("a.rs", "fn a() {}\n")]);
    let mut index = outer.index().unwrap();
    index.remove_path(Path::new("lib")).unwrap();
    index.write().unwrap();
    fs::remove_dir_all(dir.path().join("lib")).unwrap();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let left_out = git_repo
        .extract_tree_to_dir("HEAD", out.path(), true, Path::new(""))
        .unwrap();
    assert!(left_out.is_empty());
    assert!(out.path().join("lib/a.rs").is_file());
}

#[test]
fn a_changed_submodule_lists_its_own_files() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(
        &outer,
        "vendor/lib",
        &[("src/a.rs", "fn a() {}\n"), ("src/b.rs", "fn b() {}\n")],
    );
    bump_submodule(&outer, "vendor/lib", &[("src/a.rs", "fn a() { 1; }\n")]);
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let changes = git_repo.changes_since_in_workdir("HEAD~1", true).unwrap();
    let paths: Vec<&Path> = changes.iter().map(|c| c.path.as_path()).collect();
    assert_eq!(paths, [Path::new("vendor/lib/src/a.rs")]);
    let plain = git_repo.changes_since_in_workdir("HEAD~1", false).unwrap();
    let plain: Vec<&Path> = plain.iter().map(|c| c.path.as_path()).collect();
    assert_eq!(plain, [Path::new("vendor/lib")]);
}

/// Run `git` with `args` in `dir`; whether it ran and succeeded.
fn git_ran(dir: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@test.com"])
        .args(args)
        .current_dir(dir)
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn a_moved_submodule_is_read_with_the_submodules_it_holds() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "lib", &[("lib.rs", "fn lib() {}\n")]);
    let lib = outer.find_submodule("lib").unwrap().open().unwrap();
    add_submodule(&lib, "inner", &[("inner.rs", "fn inner() {}\n")]);
    bump_submodule(&outer, "lib", &[]);
    // libgit2 alone cannot move a submodule as `git mv` does.
    if !git_ran(dir.path(), &["mv", "lib", "lib2"])
        || !git_ran(dir.path(), &["commit", "-qm", "move"])
    {
        return;
    }
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let left_out = git_repo
        .extract_tree_to_dir("HEAD~1", out.path(), true, Path::new(""))
        .unwrap();
    assert!(
        left_out.is_empty(),
        "{:?}",
        left_out.first().map(|l| &l.advice)
    );
    assert!(out.path().join("lib/lib.rs").is_file());
    assert!(out.path().join("lib/inner/inner.rs").is_file());
}

#[test]
fn only_the_submodules_under_the_path_analyzed_are_read() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "src/lib", &[("a.rs", "fn a() {}\n")]);
    add_submodule(&outer, "vendor/dep", &[("b.rs", "fn b() {}\n")]);
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let written = |under: &str| {
        let out = tempfile::tempdir().unwrap();
        git_repo
            .extract_tree_to_dir("HEAD", out.path(), true, Path::new(under))
            .unwrap();
        (
            out.path().join("src/lib/a.rs").is_file(),
            out.path().join("vendor/dep/b.rs").is_file(),
        )
    };
    assert_eq!(written(""), (true, true));
    assert_eq!(written("src"), (true, false));
    assert_eq!(written("src/lib/deeper"), (true, false));
}

#[test]
fn a_tree_entry_that_names_a_place_outside_its_directory_is_not_written() {
    let (dir, repo) = superproject(&[("main.rs", "fn main() {}\n")]);
    let blob = repo.blob(b"x").unwrap();
    // A tree git would refuse to build: its entries are written raw.
    let mut raw = Vec::new();
    for name in [".GIT", "..", r"a\b", "ok.rs"] {
        raw.extend_from_slice(format!("100644 {name}\0").as_bytes());
        raw.extend_from_slice(blob.as_bytes());
    }
    let tree = repo
        .odb()
        .unwrap()
        .write(git2::ObjectType::Tree, &raw)
        .unwrap();
    let tree = repo.find_tree(tree).unwrap();
    let sig =
        git2::Signature::new("Test", "test@test.com", &git2::Time::new(1_700_000_000, 0)).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "raw", &tree, &[&head])
        .unwrap();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    git_repo
        .extract_tree_to_dir("HEAD", out.path(), false, Path::new(""))
        .unwrap();
    let mut names: Vec<String> = fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    // The `.git` is the mark of the directory, not the tree's `.GIT`.
    assert_eq!(names, [".git", "ok.rs"]);
    assert_eq!(fs::read_dir(out.path().join(".git")).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn an_exclude_file_that_cannot_be_read_does_not_stop_the_extraction() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, _) = superproject(&[("a.rs", "fn a() {}\n")]);
    let exclude = dir.path().join(".git/info/exclude");
    fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    fs::write(&exclude, "a.rs\n").unwrap();
    fs::set_permissions(&exclude, fs::Permissions::from_mode(0o000)).unwrap();
    let repo = GitRepo::open(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let written = repo.extract_tree_to_dir("HEAD", out.path(), false, Path::new(""));
    fs::set_permissions(&exclude, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(written.is_ok(), "{:?}", written.err());
    assert!(out.path().join("a.rs").is_file());
}

/// Three commits editing `a.rs` and `b.rs` together, at 1, 2 and 3
/// million seconds.
fn paired_edits(repo: &Repository) {
    for i in 1..=3_i64 {
        make_commit_at(
            repo,
            &[
                (
                    "a.rs",
                    &format!(
                        "fn a() {{\n    let x = {i};\n    let y = x + 1;\n    println!(\"{{y}}\");\n}}\n"
                    ),
                ),
                ("b.rs", &format!("fn b() {{ let z = {i}; }}\n")),
            ],
            "edit both",
            i * 1_000_000,
        );
    }
}

/// The commits of [`paired_edits`], then a pure move of `a.rs` to
/// `moved.rs`. Returns the id of the last edit, before the move.
fn repo_with_move() -> (tempfile::TempDir, Repository, git2::Oid) {
    let (dir, repo) = create_test_repo();
    paired_edits(&repo);
    let last = repo.head().unwrap().peel_to_commit().unwrap().id();
    move_at(&repo, "a.rs", "moved.rs", 4_000_000);
    (dir, repo, last)
}

/// Stage the removal of `a.rs`, so the commit `make_commit_at` writes
/// next holds the move of it to `moved.rs`.
fn stage_removal_of_a(repo: &Repository) {
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("a.rs")).unwrap();
    index.write().unwrap();
}

#[test]
fn co_changes_follow_renames() {
    let (dir, _repo, _last) = repo_with_move();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 30).unwrap();

    assert_eq!(history.commits[Path::new("moved.rs")], 3);
    assert_eq!(history.commits[Path::new("b.rs")], 3);
    assert!(
        !history.commits.contains_key(Path::new("a.rs")),
        "the old name is no entry of its own"
    );
    assert_eq!(history.co_changes.len(), 3);
    for pair in &history.co_changes {
        assert_eq!(
            pair.as_slice(),
            [Path::new("b.rs"), Path::new("moved.rs")],
            "every edit pairs the two files, under the new name"
        );
    }
}

#[test]
fn co_change_history_follows_renames_in_both_directions() {
    let (dir, _repo, _last) = repo_with_move();
    let git_repo = GitRepo::open(dir.path()).unwrap();

    for (target, other) in [("moved.rs", "b.rs"), ("b.rs", "moved.rs")] {
        let targets: HashSet<PathBuf> = [PathBuf::from(target)].into();
        let history = git_repo
            .co_change_history((None, "HEAD"), None, &targets, 30)
            .unwrap();
        assert_eq!(history.commits[Path::new(target)], 3);
        assert_eq!(history.shared[Path::new(target)][Path::new(other)], 3);
        assert_eq!(history.shared[Path::new(target)].len(), 1);
    }
}

#[test]
fn co_changes_after_the_move_exclude_the_old_edits() {
    let (dir, _repo, _last) = repo_with_move();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    // The cutoff passes only the pure move, which is no evidence.
    let history = git_repo.coupling_history(Some(3_500_000), 30).unwrap();
    assert!(history.commits.is_empty());
    assert!(history.co_changes.is_empty());
}

#[test]
fn history_ending_before_the_move_uses_the_old_name() {
    let (dir, _repo, last) = repo_with_move();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let targets: HashSet<PathBuf> = [PathBuf::from("a.rs")].into();
    let history = git_repo
        .co_change_history((None, &last.to_string()), None, &targets, 30)
        .unwrap();
    assert_eq!(history.commits[Path::new("a.rs")], 3);
    assert_eq!(history.shared[Path::new("a.rs")][Path::new("b.rs")], 3);

    let coupling = git_repo.coupling_history(None, 30).unwrap();
    assert!(
        !coupling.commits.contains_key(Path::new("a.rs")),
        "over the whole history the edits count under the new name"
    );
}

#[test]
fn a_name_reused_after_a_move_is_not_the_moved_file() {
    let (dir, repo, _last) = repo_with_move();
    make_commit_at(&repo, &[("a.rs", "fn other() {}\n")], "new a", 5_000_000);

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 30).unwrap();
    assert_eq!(history.commits[Path::new("a.rs")], 1);
    assert_eq!(history.commits[Path::new("moved.rs")], 3);
}

/// A repo where a sweep commit holds the pure move of `a.rs` and a filler
/// file: 3 raw deltas, 1 file of evidence. Edits of `a.rs` and `b.rs`
/// come before it, and one edit of `moved.rs` and `b.rs` after.
fn repo_with_sweep() -> (tempfile::TempDir, Repository) {
    let (dir, repo) = create_test_repo();
    paired_edits(&repo);
    stage_removal_of_a(&repo);
    make_commit_at(
        &repo,
        &[
            (
                "moved.rs",
                &fs::read_to_string(dir.path().join("a.rs")).unwrap(),
            ),
            ("filler0.rs", "fn f0() {}\n"),
        ],
        "sweep",
        4_000_000,
    );
    make_commit_at(
        &repo,
        &[
            (
                "moved.rs",
                "fn a() {\n    let x = 4;\n    let y = x + 1;\n    println!(\"{y} end\");\n}\n",
            ),
            ("b.rs", "fn b() { let z = 4; }\n"),
        ],
        "edit both",
        5_000_000,
    );
    (dir, repo)
}

#[test]
fn moves_are_learned_in_a_commit_skipped_as_a_sweep() {
    let (dir, _repo) = repo_with_sweep();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    // Cap of 2: the sweep (move + filler) is 3 raw deltas, over it, though
    // the files of evidence in it are one.
    let history = git_repo.coupling_history(None, 2).unwrap();
    assert_eq!(
        history.commits[Path::new("moved.rs")],
        4,
        "the three edits before the move count under the new name"
    );
    assert_eq!(history.commits[Path::new("b.rs")], 4);
    assert!(
        history
            .commits
            .keys()
            .all(|p| !p.display().to_string().starts_with("filler")),
        "the sweep is no evidence: {:?}",
        history.commits.keys().collect::<Vec<_>>()
    );
    assert_eq!(history.co_changes.len(), 4);
}

#[test]
fn impact_pairs_are_learned_through_a_skipped_sweep() {
    let (dir, _repo) = repo_with_sweep();
    let git_repo = GitRepo::open(dir.path()).unwrap();
    let targets: HashSet<PathBuf> = [PathBuf::from("moved.rs")].into();
    let history = git_repo
        .co_change_history((None, "HEAD"), None, &targets, 2)
        .unwrap();
    assert_eq!(history.commits[Path::new("moved.rs")], 4);
    assert_eq!(history.shared[Path::new("moved.rs")][Path::new("b.rs")], 4);
    assert!(
        history.shared[Path::new("moved.rs")]
            .keys()
            .all(|p| !p.display().to_string().starts_with("filler")),
        "the sweep is no evidence"
    );
}

#[test]
fn a_rename_with_an_edit_counts_once() {
    let (dir, repo) = create_test_repo();
    paired_edits(&repo);
    // Move a.rs changing one line: similar enough to read as a rename.
    stage_removal_of_a(&repo);
    make_commit_at(
        &repo,
        &[
            (
                "moved.rs",
                "fn a() {\n    let x = 4;\n    let y = x + 1;\n    println!(\"{y} end\");\n}\n",
            ),
            ("b.rs", "fn b() { let z = 4; }\n"),
        ],
        "move with edit",
        4_000_000,
    );

    let git_repo = GitRepo::open(dir.path()).unwrap();
    let history = git_repo.coupling_history(None, 30).unwrap();
    assert_eq!(
        history.commits[Path::new("moved.rs")],
        4,
        "the rename with an edit is one more commit of the one file"
    );
    assert!(
        !history.commits.contains_key(Path::new("a.rs")),
        "no invented change under the old name"
    );
}
