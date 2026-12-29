use crate::options::OutputMode;
use std::io::Write;
use std::path::PathBuf;

use tempfile::tempdir;

use super::analyzer::SmellKind;
use crate::walk::{ExcludeFilter, WalkConfig};

#[test]
fn finds_long_function_with_correct_count() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("example.rs");

    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn long_func() {{").unwrap();
    // 55 body lines > default 50
    for i in 0..55 {
        writeln!(f, "    let x{i} = {i};").unwrap();
    }
    writeln!(f, "}}").unwrap();

    let spec = crate::lang::language::detect(&file).unwrap();
    let result = super::analyze_file(&file, spec, 50, 4, false)
        .unwrap()
        .unwrap();

    let long_fns: Vec<_> = result
        .smells
        .smells
        .iter()
        .filter(|s| s.kind == SmellKind::LongFunction)
        .collect();
    assert_eq!(long_fns.len(), 1);
    assert!(long_fns[0].detail.contains("long_func"));
}

#[test]
fn finds_todo_debt_in_comments() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("debt.rs");

    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn main() {{").unwrap();
    writeln!(f, "    // TODO: fix this").unwrap();
    writeln!(f, "    // FIXME: also broken").unwrap();
    writeln!(f, "    let x = 1;").unwrap();
    writeln!(f, "}}").unwrap();

    let spec = crate::lang::language::detect(&file).unwrap();
    let result = super::analyze_file(&file, spec, 50, 4, false)
        .unwrap()
        .unwrap();

    let todos: Vec<_> = result
        .smells
        .smells
        .iter()
        .filter(|s| s.kind == SmellKind::TodoDebt)
        .collect();
    assert_eq!(todos.len(), 2);
    assert!(todos[0].detail.contains("TODO"));
    assert!(todos[1].detail.contains("FIXME"));
}

#[test]
fn finds_long_params_single_line() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("params.rs");

    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn many(a: i32, b: i32, c: i32, d: i32, e: i32) {{").unwrap();
    writeln!(f, "    let x = a;").unwrap();
    writeln!(f, "}}").unwrap();

    let spec = crate::lang::language::detect(&file).unwrap();
    let result = super::analyze_file(&file, spec, 50, 4, false)
        .unwrap()
        .unwrap();

    let params: Vec<_> = result
        .smells
        .smells
        .iter()
        .filter(|s| s.kind == SmellKind::LongParameterList)
        .collect();
    assert_eq!(params.len(), 1);
    assert!(params[0].detail.contains("5 params"));
}

#[test]
fn no_smells_for_clean_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("clean.rs");

    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn add(a: i32, b: i32) -> i32 {{").unwrap();
    writeln!(f, "    a + b").unwrap();
    writeln!(f, "}}").unwrap();

    let spec = crate::lang::language::detect(&file).unwrap();
    let result = super::analyze_file(&file, spec, 50, 4, false).unwrap();
    assert!(result.is_none(), "clean file should have no smells");
}

#[test]
fn run_on_files_with_smell() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("big.rs");
    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn big() {{").unwrap();
    for i in 0..55 {
        writeln!(f, "    let x{i} = {i};").unwrap();
    }
    writeln!(f, "}}").unwrap();

    for output in [
        OutputMode::Table,
        OutputMode::Json,
        OutputMode::Github,
        OutputMode::Codeclimate,
    ] {
        let files = std::slice::from_ref(&file);
        let result = super::run_on_files(files, output, Some(20), 50, 4, false);
        assert!(result.is_ok(), "{output:?} should succeed");
    }
}

#[test]
fn run_on_files_empty_list() {
    let result = super::run_on_files(&[], OutputMode::Table, Some(20), 50, 4, false);
    assert!(result.is_ok());
}

#[test]
fn run_on_files_skips_unknown_extension() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("data.xyz");
    std::fs::write(&file, "hello world").unwrap();

    let result = super::run_on_files(&[file], OutputMode::Table, Some(20), 50, 4, false);
    assert!(result.is_ok());
}

#[test]
fn run_on_files_json_empty() {
    let result = super::run_on_files(&[], OutputMode::Json, Some(20), 50, 4, false);
    assert!(result.is_ok());
}

#[test]
fn run_on_files_nonexistent_path_skips() {
    let paths = vec![PathBuf::from("/nonexistent/path/fake.rs")];
    let result = super::run_on_files(&paths, OutputMode::Table, Some(20), 50, 4, false);
    assert!(
        result.is_ok(),
        "nonexistent files should be skipped, not panic"
    );
}

#[test]
fn run_with_smell() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("big3.rs");
    let mut f = std::fs::File::create(&file).unwrap();
    writeln!(f, "fn big() {{").unwrap();
    for i in 0..55 {
        writeln!(f, "    let x{i} = {i};").unwrap();
    }
    writeln!(f, "}}").unwrap();

    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), true, &filter);
    for output in [
        OutputMode::Github,
        OutputMode::Codeclimate,
        OutputMode::Short,
        OutputMode::Terse,
    ] {
        let result = super::run(&cfg, output, Some(20), 50, 4);
        assert!(result.is_ok(), "{output:?} should succeed");
    }
}

#[test]
fn analyze_file_returns_none_for_unsupported_language() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("data.json");
    std::fs::write(&file, "{\"key\": \"value\"}\n").unwrap();
    let spec = crate::lang::language::detect(&file).unwrap();
    // JSON has no function detection markers → returns None
    let result = super::analyze_file(&file, spec, 50, 4, false).unwrap();
    assert!(result.is_none(), "JSON should have no markers, return None");
}

#[test]
fn smells_of_inline_tests_are_left_out_when_tests_are_excluded() {
    let (_dir, file) = crate::test_blocks::tests::source_with_test_module();
    let spec = crate::lang::language::detect(&file).unwrap();
    let total = |exclude_tests| {
        super::analyze_file(&file, spec, 50, 4, exclude_tests)
            .unwrap()
            .map_or(0, |found| found.total)
    };
    assert_eq!(total(true), 0);
    assert!(total(false) > 0, "five parameters are a smell");
}
