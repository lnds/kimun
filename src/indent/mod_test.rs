use super::*;
use crate::lang::language::detect;
use crate::options::OutputMode;
use crate::walk::{ExcludeFilter, WalkConfig};
use std::fs;

#[test]
fn run_on_rust_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.rs"),
        "fn main() {\n    let x = 1;\n    if x > 0 {\n        println!(\"hi\");\n    }\n}\n",
    )
    .unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, OutputMode::Table).unwrap();
}

#[test]
fn run_json_output() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.rs"),
        "fn main() {\n    let x = 1;\n}\n",
    )
    .unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, OutputMode::Json).unwrap();
}

#[test]
fn analyze_file_returns_none_for_comment_only_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comments.rs");
    // A file with only comments has no code lines → analyze returns None
    fs::write(&path, "// This is a comment\n// Another comment\n").unwrap();
    let spec = detect(&path).unwrap();
    let result = analyze_file(&path, spec, false).unwrap();
    assert!(result.is_none(), "comment-only file should return None");
}

#[test]
fn run_short_format() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.rs"),
        "fn main() {\n    println!(\"hi\");\n}\n",
    )
    .unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, OutputMode::Short).unwrap();
}

#[test]
fn run_terse_format() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.rs"), "fn main() {}\n").unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, OutputMode::Terse).unwrap();
}

#[test]
fn analyze_file_leaves_inline_tests_out_when_they_are_excluded() {
    let (_dir, path) = crate::test_blocks::tests::source_with_test_module();
    let spec = detect(&path).unwrap();
    let production = analyze_file(&path, spec, true).unwrap().unwrap();
    let everything = analyze_file(&path, spec, false).unwrap().unwrap();
    assert_eq!(production.code_lines, 3);
    assert_eq!(everything.code_lines, 14);
}
