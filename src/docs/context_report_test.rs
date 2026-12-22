use super::*;
use crate::walk::ExcludeFilter;
use std::{fs, path::Path};

fn report(root: &Path) -> serde_json::Value {
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    let report = collect(&cfg).unwrap();
    print_report(&report, None);
    serde_json::to_value(json(&report)).unwrap()
}

#[test]
fn bridge_preserves_direct_budget_and_reports_imports_per_load() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("AGENTS.md"), format!("{}\n", "0".repeat(400))).unwrap();
    fs::write(root.join("CLAUDE.md"), "@AGENTS.md\n").unwrap();
    fs::create_dir(root.join("api")).unwrap();
    fs::write(root.join("api/CLAUDE.md"), "@../AGENTS.md\n").unwrap();
    let result = report(root);
    assert_eq!(result["schema_version"], 1);
    let loads = result["loads"].as_array().unwrap();
    assert_eq!(loads.len(), 3);
    assert_eq!(loads[0]["agent"], "agents");
    assert_eq!(loads[0]["effective_tokens"], 101);
    assert_eq!(loads[1]["effective_tokens"], 108);
    assert_eq!(loads[2]["tokens"], 3);
    assert_eq!(loads[2]["imported_tokens"], 101);
    assert_eq!(loads[2]["effective_tokens"], 104);
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    run(&cfg, OutputMode::Short, None, Some(101)).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loads over --max-tokens: . [agents] (101 direct tokens)"
    );
}

#[test]
fn imports_respect_the_walk_and_do_not_expand_for_other_families() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::write(root.join(".gitignore"), "ignored.md\n").unwrap();
    fs::write(root.join("ignored.md"), "ignored").unwrap();
    fs::write(root.join("GEMINI.md"), "@guide.md").unwrap();
    fs::write(root.join("CLAUDE.md"), "@guide.md\n@ignored.md").unwrap();
    fs::write(root.join("guide.md"), "content").unwrap();
    let result = report(root);
    let loads = &result["loads"];
    assert_eq!(loads[0]["imported_tokens"], 2);
    assert_eq!(loads[0]["import_warnings"][0]["line"], 2);
    assert_eq!(loads[1]["imported_tokens"], 0);
}

#[cfg(unix)]
#[test]
fn neither_direct_nor_imported_links_can_escape() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    fs::create_dir(&root).unwrap();
    let outside = dir.path().join("outside.md");
    fs::write(&outside, "x".repeat(400)).unwrap();
    for name in ["AGENTS.md", "link.md"] {
        std::os::unix::fs::symlink(&outside, root.join(name)).unwrap();
    }
    fs::write(root.join("CLAUDE.md"), "@link.md @AGENTS.md").unwrap();
    let result = report(&root);
    assert_eq!(result["files"].as_array().unwrap().len(), 1);
    assert_eq!(result["unmeasured"][0]["path"], "AGENTS.md");
    assert_eq!(result["unmeasured"][0]["reason"], "outside-root");
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(&root, true, &filter);
    assert!(run(&cfg, OutputMode::Json, None, Some(10)).is_err());
    assert_eq!(result["loads"][0]["imported_tokens"], 0);
}

#[cfg(unix)]
#[test]
fn a_direct_local_alias_expands_the_source_only_for_claude() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("AGENTS.md"), "@guide.md").unwrap();
    fs::write(root.join("guide.md"), "text").unwrap();
    std::os::unix::fs::symlink("AGENTS.md", root.join("CLAUDE.md")).unwrap();
    let result = report(root);
    assert_eq!(result["loads"][0]["imported_tokens"], 0);
    assert_eq!(result["loads"][1]["imported_tokens"], 1);
}

#[test]
fn an_unreadable_instruction_cannot_pass_a_direct_limit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("AGENTS.md"), [0xff]).unwrap();
    fs::write(root.join("CLAUDE.md"), "readable").unwrap();
    let result = report(root);
    assert_eq!(
        result["unmeasured"][0],
        serde_json::json!({"path":"AGENTS.md","role":"instructions","reason":"unreadable"})
    );
    assert_eq!(result["loads"][0]["tokens"], 2);
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    assert!(run(&cfg, OutputMode::Short, None, Some(100)).is_err());
    run(&cfg, OutputMode::Short, None, None).unwrap();
}
