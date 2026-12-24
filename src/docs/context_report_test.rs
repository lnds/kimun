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
    run(&cfg, OutputMode::Short, None, Some(101), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), false).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loads over --max-tokens: . [agents] (101 direct tokens)"
    );
    let err = run(&cfg, OutputMode::Short, None, Some(101), true).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loads over --max-tokens: api [claude] (108 estimated tokens), . [claude] (104 estimated tokens)"
    );
    run(&cfg, OutputMode::Short, None, Some(108), true).unwrap();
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
    assert!(run(&cfg, OutputMode::Json, None, Some(10), false).is_err());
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
    assert!(run(&cfg, OutputMode::Short, None, Some(100), false).is_err());
    run(&cfg, OutputMode::Short, None, None, false).unwrap();
}

#[cfg(unix)]
#[test]
fn direct_symlink_to_repo_file_is_measured_from_subdirectory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::create_dir_all(root.join("pkg/api")).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs/guide.md"), "0".repeat(80)).unwrap();
    fs::write(
        root.join("AGENTS.md"),
        format!("@docs/guide.md\n{}", "a".repeat(69)),
    )
    .unwrap();
    // Sibling file with the same basename as the root symlink target must not collide.
    fs::write(root.join("pkg/api/AGENTS.md"), "local sibling\n").unwrap();
    std::os::unix::fs::symlink("../../AGENTS.md", root.join("pkg/api/CLAUDE.md")).unwrap();

    let sub = root.join("pkg/api");
    let result = report(&sub);
    assert!(
        result["unmeasured"].as_array().unwrap().is_empty(),
        "{result}"
    );
    let loads = result["loads"].as_array().unwrap();
    let claude = loads.iter().find(|l| l["agent"] == "claude").unwrap();
    let agents = loads.iter().find(|l| l["agent"] == "agents").unwrap();
    assert_eq!(claude["tokens"], 21);
    assert_eq!(claude["imported_tokens"], 20);
    assert_eq!(claude["effective_tokens"], 41);
    assert_eq!(agents["tokens"], 4);

    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(&sub, true, &filter);
    run(&cfg, OutputMode::Short, None, Some(1000), false).unwrap();
}

#[cfg(unix)]
#[test]
fn direct_symlink_to_ignored_or_non_markdown_repo_file_is_still_measured() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::write(root.join(".gitignore"), "notes.txt\n").unwrap();
    fs::write(root.join("notes.txt"), "0".repeat(40)).unwrap();
    fs::create_dir_all(root.join("pkg/api")).unwrap();
    std::os::unix::fs::symlink("../../notes.txt", root.join("pkg/api/CLAUDE.md")).unwrap();

    let sub = root.join("pkg/api");
    let result = report(&sub);
    assert!(
        result["unmeasured"].as_array().unwrap().is_empty(),
        "{result}"
    );
    assert_eq!(result["loads"][0]["tokens"], 10);
}

#[test]
fn non_markdown_imports_are_measured_and_excluded_ones_still_warn() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::create_dir_all(root.join("config")).unwrap();
    fs::write(root.join(".gitignore"), "config/rules.json\n").unwrap();
    fs::write(root.join("package.json"), r#"{"deps":{"@types/node":"1"}}"#).unwrap();
    fs::write(root.join("config/rules.json"), r#"{"strict":true}"#).unwrap();
    fs::write(
        root.join("CLAUDE.md"),
        "Uses @package.json, @types/node, @pytest.fixture and @config/rules.json.\n",
    )
    .unwrap();

    let result = report(root);
    let claude = &result["loads"][0];
    assert_eq!(
        claude["imported_files"],
        serde_json::json!(["package.json"])
    );
    assert!(claude["imported_tokens"].as_u64().unwrap() > 0);
    let warnings = claude["import_warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["reason"], "missing-or-excluded");
}

#[test]
fn with_imports_measures_subdirectory_bridge_and_keeps_exclude_globs_anchored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::create_dir_all(root.join("pkg/api")).unwrap();
    fs::write(root.join("AGENTS.md"), format!("{}\n", "0".repeat(400))).unwrap();
    fs::write(root.join("pkg/api/AGENTS.md"), "local\n").unwrap();
    fs::write(root.join("pkg/api/CLAUDE.md"), "@../../AGENTS.md\n").unwrap();

    let sub = root.join("pkg/api");
    // `--exclude AGENTS.md` is anchored at `pkg/api`, so it excludes `pkg/api/AGENTS.md`
    // without falsely excluding the root `AGENTS.md`.
    let filter = ExcludeFilter::new(&[], &[], &[], &["AGENTS.md".into()]);
    let cfg = WalkConfig::new(&sub, true, &filter);
    let rep = collect(&cfg).unwrap();
    let val = serde_json::to_value(json(&rep)).unwrap();
    let loads = val["loads"].as_array().unwrap();
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0]["imported_files"], serde_json::json!(["AGENTS.md"]));
    assert_eq!(loads[0]["effective_tokens"], 106);

    run(&cfg, OutputMode::Short, None, Some(50), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(50), true).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loads over --max-tokens: . [claude] (106 estimated tokens)"
    );
    run(&cfg, OutputMode::Short, None, Some(106), true).unwrap();
}

#[test]
fn with_imports_fails_on_oversized_and_excluded_existing_imports() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::write(root.join("huge.md"), "a".repeat(1024 * 1024 + 1)).unwrap();
    fs::write(root.join("CLAUDE.md"), "@huge.md\n").unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    run(&cfg, OutputMode::Short, None, Some(100), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err.to_string().contains("existing import was not measured"),
        "{err}"
    );

    let dir2 = tempfile::tempdir().unwrap();
    let root2 = dir2.path();
    git2::Repository::init(root2).unwrap();
    fs::write(root2.join(".gitignore"), "secret.json\n").unwrap();
    fs::write(root2.join("secret.json"), r#"{"a":1}"#).unwrap();
    fs::write(root2.join("CLAUDE.md"), "@secret.json\n").unwrap();
    let cfg2 = WalkConfig::new(root2, true, &filter);
    run(&cfg2, OutputMode::Short, None, Some(100), false).unwrap();
    let err2 = run(&cfg2, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err2.to_string()
            .contains("existing import was not measured"),
        "{err2}"
    );
}

#[cfg(unix)]
#[test]
fn imported_symlinks_resolve_inside_repo_and_fail_with_imports_when_escaping() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    fs::create_dir_all(root.join("docs")).unwrap();
    git2::Repository::init(&root).unwrap();
    fs::write(root.join("docs/real.md"), "0".repeat(80)).unwrap();
    std::os::unix::fs::symlink("docs/real.md", root.join("link.md")).unwrap();
    fs::write(root.join("CLAUDE.md"), "@link.md @docs/real.md\n").unwrap();

    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(&root, true, &filter);
    let rep = collect(&cfg).unwrap();
    let val = serde_json::to_value(json(&rep)).unwrap();
    // Deduplicated to one canonical target, measured once (20 tokens).
    assert_eq!(
        val["loads"][0]["imported_files"],
        serde_json::json!(["docs/real.md"])
    );
    assert_eq!(val["loads"][0]["imported_tokens"], 20);
    run(&cfg, OutputMode::Short, None, Some(100), true).unwrap();

    // Escaping symlink import cannot falsely pass --with-imports.
    let outside = dir.path().join("outside.md");
    fs::write(&outside, "x".repeat(400)).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("escape.md")).unwrap();
    fs::write(root.join("CLAUDE.md"), "@escape.md\n").unwrap();
    run(&cfg, OutputMode::Short, None, Some(100), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err.to_string().contains("existing import was not measured"),
        "{err}"
    );
}

#[test]
fn with_imports_warns_without_failing_on_missing_cycle_depth_and_personal_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("CLAUDE.md"),
        "@missing.md @~/.claude/personal.md @a.md\n",
    )
    .unwrap();
    fs::write(root.join("a.md"), "@b.md @CLAUDE.md\n").unwrap();
    fs::write(root.join("b.md"), "@c.md\n").unwrap();
    fs::write(root.join("c.md"), "@d.md\n").unwrap();
    fs::write(root.join("d.md"), "@e.md\n").unwrap();
    fs::write(root.join("e.md"), "deep\n").unwrap();

    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    let rep = collect(&cfg).unwrap();
    let val = serde_json::to_value(json(&rep)).unwrap();
    let reasons: Vec<_> = val["loads"][0]["import_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["reason"].as_str().unwrap())
        .collect();
    assert!(reasons.contains(&"missing-or-excluded"), "{reasons:?}");
    assert!(reasons.contains(&"outside-root"), "{reasons:?}");
    assert!(reasons.contains(&"cycle"), "{reasons:?}");
    assert!(reasons.contains(&"depth-limit"), "{reasons:?}");
    run(&cfg, OutputMode::Short, None, Some(100), true).unwrap();
}

#[test]
fn with_imports_cli_flag_requires_max_tokens() {
    use clap::Parser;
    assert!(crate::cli::Cli::try_parse_from(["km", "docs", "context", "--with-imports"]).is_err());
    assert!(
        crate::cli::Cli::try_parse_from([
            "km",
            "docs",
            "context",
            "--max-tokens",
            "100",
            "--with-imports"
        ])
        .is_ok()
    );
}
