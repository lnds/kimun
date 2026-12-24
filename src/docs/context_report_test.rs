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
fn with_imports_measures_subdirectory_bridge_and_excludes_outside_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::create_dir_all(root.join("pkg/api")).unwrap();
    fs::create_dir_all(root.join("pkg/other")).unwrap();
    fs::create_dir_all(root.join("shared")).unwrap();
    fs::write(root.join("AGENTS.md"), format!("{}\n", "0".repeat(400))).unwrap();
    fs::write(root.join("pkg/AGENTS.md"), "pkg guide\n").unwrap();
    fs::write(root.join("shared/rules.md"), "shared rules\n").unwrap();
    fs::write(root.join("pkg/other/notes.md"), "other notes\n").unwrap();
    fs::write(root.join("pkg/api/AGENTS.md"), "local\n").unwrap();
    fs::write(root.join("pkg/api/CLAUDE.md"), "@../../AGENTS.md\n").unwrap();

    let sub = root.join("pkg/api");
    // Without excluding AGENTS.md, the subdirectory bridge measures and gates on root AGENTS.md.
    let unrelated = ExcludeFilter::new(&[], &[], &[], &["shared/*.md".into()]);
    let bridge_cfg = WalkConfig::new(&sub, true, &unrelated);
    let bridge_val = serde_json::to_value(json(&collect(&bridge_cfg).unwrap())).unwrap();
    let bridge_claude = bridge_val["loads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["agent"] == "claude")
        .unwrap();
    assert_eq!(
        bridge_claude["imported_files"],
        serde_json::json!(["AGENTS.md"])
    );
    assert_eq!(bridge_claude["effective_tokens"], 106);
    run(&bridge_cfg, OutputMode::Short, None, Some(50), false).unwrap();
    let err = run(&bridge_cfg, OutputMode::Short, None, Some(50), true).unwrap_err();
    assert_eq!(
        err.to_string(),
        "loads over --max-tokens: . [claude] (106 estimated tokens)"
    );
    run(&bridge_cfg, OutputMode::Short, None, Some(106), true).unwrap();

    // `--exclude AGENTS.md` excludes both `pkg/api/AGENTS.md` and root `AGENTS.md`.
    let filter = ExcludeFilter::new(&[], &[], &[], &["AGENTS.md".into()]);
    let cfg = WalkConfig::new(&sub, true, &filter);
    let rep = collect(&cfg).unwrap();
    let val = serde_json::to_value(json(&rep)).unwrap();
    let loads = val["loads"].as_array().unwrap();
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0]["imported_files"], serde_json::json!([]));
    assert_eq!(loads[0]["imported_tokens"], 0);
    assert_eq!(
        loads[0]["import_warnings"],
        serde_json::json!([{
            "file": "pkg/api/CLAUDE.md",
            "line": 1,
            "import": "../../AGENTS.md",
            "reason": "missing-or-excluded",
        }])
    );
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("existing import was not measured"), "{msg}");
    assert!(
        msg.contains("pkg/api/CLAUDE.md:1 (../../AGENTS.md: missing-or-excluded)"),
        "{msg}"
    );

    // `--exclude **/AGENTS.md` also excludes intermediate `pkg/AGENTS.md`.
    fs::write(root.join("pkg/api/CLAUDE.md"), "@../AGENTS.md\n").unwrap();
    let deep_filter = ExcludeFilter::new(&[], &[], &[], &["**/AGENTS.md".into()]);
    let deep_cfg = WalkConfig::new(&sub, true, &deep_filter);
    let deep_val = serde_json::to_value(json(&collect(&deep_cfg).unwrap())).unwrap();
    assert_eq!(
        deep_val["loads"][0]["imported_files"],
        serde_json::json!([])
    );
    assert_eq!(
        deep_val["loads"][0]["import_warnings"][0]["import"],
        "../AGENTS.md"
    );

    // `--exclude shared/*.md` excludes `<root>/shared/rules.md` while keeping root `AGENTS.md`.
    fs::write(
        root.join("pkg/api/CLAUDE.md"),
        "@../../AGENTS.md @../../shared/rules.md\n",
    )
    .unwrap();
    let shared_val = serde_json::to_value(json(&collect(&bridge_cfg).unwrap())).unwrap();
    let shared_claude = shared_val["loads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["agent"] == "claude")
        .unwrap();
    assert_eq!(
        shared_claude["imported_files"],
        serde_json::json!(["AGENTS.md"])
    );
    assert_eq!(
        shared_claude["import_warnings"],
        serde_json::json!([{
            "file": "pkg/api/CLAUDE.md",
            "line": 1,
            "import": "../../shared/rules.md",
            "reason": "missing-or-excluded",
        }])
    );

    // `--exclude pkg/other/**` keeps `pkg/api/*` while excluding sibling `pkg/other/*` imports.
    fs::write(
        root.join("pkg/api/CLAUDE.md"),
        "@../../AGENTS.md @../other/notes.md\n",
    )
    .unwrap();
    let other_filter = ExcludeFilter::new(&[], &[], &[], &["pkg/other/**".into()]);
    let other_cfg = WalkConfig::new(&sub, true, &other_filter);
    let other_val = serde_json::to_value(json(&collect(&other_cfg).unwrap())).unwrap();
    assert_eq!(other_val["files"].as_array().unwrap().len(), 2);
    let other_claude = other_val["loads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["agent"] == "claude")
        .unwrap();
    assert_eq!(
        other_claude["imported_files"],
        serde_json::json!(["AGENTS.md"])
    );
    assert_eq!(
        other_claude["import_warnings"],
        serde_json::json!([{
            "file": "pkg/api/CLAUDE.md",
            "line": 1,
            "import": "../other/notes.md",
            "reason": "missing-or-excluded",
        }])
    );
}

#[test]
fn with_imports_distinguishes_unreadable_and_too_large_and_keeps_same_line_warnings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff];
    fs::write(root.join("logo.png"), png).unwrap();
    fs::write(root.join("a.png"), png).unwrap();
    fs::write(root.join("b.png"), png).unwrap();
    fs::write(root.join("huge.md"), "a".repeat(1024 * 1024 + 1)).unwrap();
    fs::write(root.join("CLAUDE.md"), "@logo.png\n").unwrap();

    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    let val = serde_json::to_value(json(&collect(&cfg).unwrap())).unwrap();
    assert_eq!(
        val["loads"][0]["import_warnings"],
        serde_json::json!([{
            "file": "CLAUDE.md",
            "line": 1,
            "import": "logo.png",
            "reason": "unreadable",
        }])
    );
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err.to_string()
            .contains("CLAUDE.md:1 (logo.png: unreadable)"),
        "{err}"
    );

    fs::write(root.join("CLAUDE.md"), "@huge.md\n").unwrap();
    let huge_val = serde_json::to_value(json(&collect(&cfg).unwrap())).unwrap();
    assert_eq!(
        huge_val["loads"][0]["import_warnings"],
        serde_json::json!([{
            "file": "CLAUDE.md",
            "line": 1,
            "import": "huge.md",
            "reason": "too-large",
        }])
    );
    run(&cfg, OutputMode::Short, None, Some(100), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err.to_string().contains("CLAUDE.md:1 (huge.md: too-large)"),
        "{err}"
    );

    fs::write(root.join("CLAUDE.md"), "@a.png @b.png\n").unwrap();
    let multi_val = serde_json::to_value(json(&collect(&cfg).unwrap())).unwrap();
    assert_eq!(
        multi_val["loads"][0]["import_warnings"],
        serde_json::json!([
            {"file": "CLAUDE.md", "line": 1, "import": "a.png", "reason": "unreadable"},
            {"file": "CLAUDE.md", "line": 1, "import": "b.png", "reason": "unreadable"},
        ])
    );
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("CLAUDE.md:1 (a.png: unreadable)"), "{msg}");
    assert!(msg.contains("CLAUDE.md:1 (b.png: unreadable)"), "{msg}");
}

#[test]
fn with_imports_fails_on_excluded_existing_imports() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git2::Repository::init(root).unwrap();
    fs::write(root.join(".gitignore"), "secret.json\n").unwrap();
    fs::write(root.join("secret.json"), r#"{"a":1}"#).unwrap();
    fs::write(root.join("CLAUDE.md"), "@secret.json\n").unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(root, true, &filter);
    run(&cfg, OutputMode::Short, None, Some(100), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        err.to_string()
            .contains("CLAUDE.md:1 (secret.json: missing-or-excluded)"),
        "{err}"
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

    // Symlink to an unreadable binary reports the written mention, not the resolved target.
    let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff];
    fs::write(root.join("docs/logo.png"), png).unwrap();
    std::os::unix::fs::symlink("docs/logo.png", root.join("link.png")).unwrap();
    fs::write(root.join("CLAUDE.md"), "@link.png\n").unwrap();
    let bin_val = serde_json::to_value(json(&collect(&cfg).unwrap())).unwrap();
    assert_eq!(
        bin_val["loads"][0]["import_warnings"],
        serde_json::json!([{
            "file": "CLAUDE.md",
            "line": 1,
            "import": "link.png",
            "reason": "unreadable",
        }])
    );
    let bin_err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    assert!(
        bin_err
            .to_string()
            .contains("CLAUDE.md:1 (link.png: unreadable)"),
        "{bin_err}"
    );

    // Escaping symlink import cannot falsely pass --with-imports and must not leak target path.
    let outside = dir.path().join("outside-secret.md");
    fs::write(&outside, "x".repeat(400)).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("escape.md")).unwrap();
    fs::write(root.join("CLAUDE.md"), "@escape.md\n").unwrap();
    let escape_val = serde_json::to_value(json(&collect(&cfg).unwrap())).unwrap();
    assert_eq!(
        escape_val["loads"][0]["import_warnings"],
        serde_json::json!([{
            "file": "CLAUDE.md",
            "line": 1,
            "import": "escape.md",
            "reason": "outside-root",
        }])
    );
    run(&cfg, OutputMode::Short, None, Some(100), false).unwrap();
    let err = run(&cfg, OutputMode::Short, None, Some(100), true).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("CLAUDE.md:1 (escape.md: outside-root)"),
        "{msg}"
    );
    assert!(!msg.contains("outside-secret.md"), "{msg}");
}

#[test]
fn with_imports_warns_without_failing_on_missing_cycle_depth_and_personal_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("CLAUDE.md"),
        "@missing.md @~/.claude/personal.md @../local.md @a.md\n",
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
    let warnings = val["loads"][0]["import_warnings"].as_array().unwrap();
    let entries: Vec<_> = warnings
        .iter()
        .map(|w| (w["import"].as_str().unwrap(), w["reason"].as_str().unwrap()))
        .collect();
    assert!(
        entries.contains(&("missing.md", "missing-or-excluded")),
        "{entries:?}"
    );
    assert!(
        entries.contains(&("~/.claude/personal.md", "outside-root")),
        "{entries:?}"
    );
    assert!(
        entries.contains(&("../local.md", "outside-root")),
        "{entries:?}"
    );
    assert!(entries.contains(&("CLAUDE.md", "cycle")), "{entries:?}");
    assert!(entries.contains(&("e.md", "depth-limit")), "{entries:?}");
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
