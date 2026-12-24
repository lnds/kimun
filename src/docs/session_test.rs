use super::*;
use crate::{options::OutputMode, walk::ExcludeFilter};
use clap::Parser;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("api/ledger")).unwrap();
    fs::write(root.join("AGENTS.md"), "shadowed root").unwrap();
    fs::write(root.join("AGENTS.override.md"), "abé").unwrap();
    fs::write(root.join("api/AGENTS.md"), "module").unwrap();
    fs::write(root.join("api/ledger/AGENTS.md"), "local").unwrap();
    fs::write(root.join("CLAUDE.md"), "@AGENTS.md").unwrap();
    dir
}

fn session(root: &Path, start: &str, limit: Option<usize>) -> Result<Session, Box<dyn Error>> {
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    let options = Options {
        from: Some(start.into()),
        max_bytes: limit,
        ..Options::default()
    };
    simulate(&cfg, Agent::Codex, options)
}

fn states(session: &Session) -> Vec<&'static str> {
    session.files.iter().map(|g| g.status).collect()
}

#[test]
fn inventory_is_limited_to_candidates_on_the_session_path() {
    let dir = project();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), true, &filter);
    let inv = inventory(&cfg, Path::new("api")).unwrap();
    assert_eq!(
        inv.files,
        HashSet::from([
            "AGENTS.override.md".into(),
            "AGENTS.md".into(),
            "api/AGENTS.md".into(),
        ])
    );
}

#[test]
fn working_directory_selects_ancestors_without_descendants() {
    let dir = project();
    let root = session(dir.path(), ".", None).unwrap();
    assert_eq!(root.max_bytes, 32768);
    assert_eq!(root.loaded_bytes, 4);
    assert_eq!(root.estimated_tokens, 1);
    assert_eq!(states(&root), ["loaded", "shadowed"]);
    let api = session(dir.path(), "./api", None).unwrap();
    assert_eq!(api.loaded_bytes, 10);
    assert_eq!(api.files[2].path, Path::new("api/AGENTS.md"));
    let value = serde_json::to_value(&api).unwrap();
    assert_eq!(value["agent"], "codex");
    assert_eq!(value["schema_version"], 1);
    assert!(!value.to_string().contains("module"));
    for mode in [
        OutputMode::Table,
        OutputMode::Short,
        OutputMode::Terse,
        OutputMode::Json,
    ] {
        report::print(&api, mode, Some(1)).unwrap();
    }
}

#[test]
fn budget_is_shared_in_bytes_and_can_split_utf8() {
    let dir = project();
    let all = session(dir.path(), "api/ledger", Some(7)).unwrap();
    assert_eq!(
        states(&all),
        ["loaded", "shadowed", "truncated", "budget_exhausted"]
    );
    assert_eq!(all.loaded_bytes, 7);
    assert_eq!(all.estimated_tokens, 2);
    let partial = session(dir.path(), ".", Some(3)).unwrap();
    assert_eq!(partial.files[0].loaded_bytes, 3);
    assert_eq!(partial.estimated_tokens, 1);
    assert_eq!(session(dir.path(), "api", Some(0)).unwrap().loaded_bytes, 0);
}

#[test]
fn a_blank_override_shadows_the_default_without_consuming_budget() {
    let dir = project();
    fs::write(dir.path().join("AGENTS.override.md"), " \n ").unwrap();
    let result = session(dir.path(), "api", Some(6)).unwrap();
    assert_eq!(states(&result), ["empty", "shadowed", "loaded"]);
}

#[test]
fn ignored_guides_do_not_resurrect_lower_priority_files() {
    let dir = project();
    git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join(".gitignore"), "AGENTS.override.md\n").unwrap();
    let result = session(dir.path(), ".", None).unwrap();
    assert_eq!(states(&result), ["excluded", "shadowed"]);
    assert_eq!(result.loaded_bytes, 0);
    assert_eq!(result.excluded, 1);
}

#[test]
fn rejects_start_outside_the_walk() {
    let dir = project();
    for path in ["../", "api/../", "absent", "AGENTS.md", "/"] {
        assert!(session(dir.path(), path, None).is_err(), "{path}");
    }
}

#[cfg(unix)]
#[test]
fn does_not_follow_links_to_guides_or_directories() {
    let dir = project();
    let outside = tempfile::tempdir().unwrap();
    use std::os::unix::fs::symlink as link;
    fs::write(outside.path().join("AGENTS.md"), "external").unwrap();
    link(outside.path(), dir.path().join("other")).unwrap();
    link(
        outside.path().join("AGENTS.md"),
        dir.path().join("api/AGENTS.override.md"),
    )
    .unwrap();
    assert!(session(dir.path(), "other", None).is_err());
    let api = session(dir.path(), "api", None).unwrap();
    assert_eq!(states(&api), ["loaded", "shadowed", "excluded", "shadowed"]);
    assert_eq!(api.loaded_bytes, 4);
}

#[test]
fn session_options_are_opt_in_and_independent_of_ci() {
    let parse = |flags: &[&str]| {
        crate::cli::Cli::try_parse_from(["km", "docs", "context"].iter().chain(flags))
    };
    assert!(parse(&["--agent", "codex", "--from", "api", "--max-bytes", "12"]).is_ok());
    assert!(parse(&["--from", "api"]).is_err());
    assert!(parse(&["--max-bytes", "1"]).is_err());
    assert!(parse(&["--agent", "codex", "--max-tokens", "12"]).is_err());
}

#[test]
fn a_blank_prefix_is_truncated_and_only_included_text_spends_bytes() {
    let dir = project();
    fs::write(dir.path().join("AGENTS.override.md"), "    rules").unwrap();
    let result = session(dir.path(), "api", Some(4)).unwrap();
    assert_eq!(states(&result), ["truncated", "shadowed", "truncated"]);
    assert_eq!(result.files[0].loaded_bytes, 0);
    assert_eq!(result.files[2].loaded_bytes, 4);
    assert_eq!(result.loaded_bytes, 4);
}

#[test]
fn case_follows_the_filesystem_and_respects_the_walk() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("agents.md"), "guide").unwrap();
    let result = session(root, ".", None).unwrap();
    if root.join("AGENTS.md").is_file() {
        assert_eq!(result.loaded_bytes, 5);
        assert_eq!(result.files[0].path, Path::new("agents.md"));
        git2::Repository::init(root).unwrap();
        fs::write(root.join(".gitignore"), "agents.md\n").unwrap();
        assert_eq!(session(root, ".", None).unwrap().excluded, 1);
    } else {
        assert!(result.files.is_empty());
    }
}
