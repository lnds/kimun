use super::*;
use crate::git::submodule_fixture::{add_submodule, superproject};
use crate::lang::language::detect;
use crate::options::OutputMode;
use crate::walk::{self, ExcludeFilter, WalkConfig};
use std::fs;
use std::path::Path;

#[test]
fn run_on_empty_dir() {
    let dir = tempfile::tempdir().unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Table, gate()).unwrap();
}

#[test]
fn run_detects_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let code = "fn process() {\n    let x = read();\n    let y = transform(x);\n    write(y);\n    log(\"done\");\n    cleanup();\n}\n";
    fs::write(dir.path().join("a.rs"), code).unwrap();
    fs::write(dir.path().join("b.rs"), code).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Table, gate()).unwrap();
}

#[test]
fn run_with_report_flag() {
    let dir = tempfile::tempdir().unwrap();
    let code = "fn process() {\n    let x = read();\n    let y = transform(x);\n    write(y);\n    log(\"done\");\n    cleanup();\n}\n";
    fs::write(dir.path().join("a.rs"), code).unwrap();
    fs::write(dir.path().join("b.rs"), code).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, true, false, OutputMode::Table, gate()).unwrap();
}

#[test]
fn normalize_file_skips_comments_and_blanks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.rs");
    fs::write(
        &path,
        "// comment\n\nfn main() {\n    // another comment\n    let x = 1;\n}\n",
    )
    .unwrap();

    let spec = detect(Path::new("test.rs")).unwrap();
    let nf = normalize_file(&path, spec, false, false).unwrap().unwrap();

    assert_eq!(nf.lines.len(), 3);
    assert_eq!(nf.lines[0].content, "fn main() {");
    assert_eq!(nf.lines[1].content, "let x = 1;");
    assert_eq!(nf.lines[2].content, "}");
}

#[test]
fn normalize_file_keeps_the_code_after_a_test_block() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("middle.rs");
    fs::write(
        &path,
        "fn before() {}\n\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n\nfn after() {}\n",
    )
    .unwrap();
    let spec = detect(Path::new("middle.rs")).unwrap();
    let numbers = |exclude_tests| -> Vec<usize> {
        let nf = normalize_file(&path, spec, exclude_tests, false)
            .unwrap()
            .unwrap();
        nf.lines.iter().map(|l| l.original_line_number).collect()
    };

    assert_eq!(numbers(true), vec![1, 8]);
    assert_eq!(numbers(false), vec![1, 3, 4, 5, 6, 8]);
}

#[test]
fn normalize_file_binary_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.c");
    fs::write(&path, b"hello\x00world").unwrap();

    let spec = detect(Path::new("test.c")).unwrap();
    assert!(normalize_file(&path, spec, false, false).unwrap().is_none());
}

#[test]
fn run_json_with_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let code = "fn process() {\n    let x = read();\n    let y = transform(x);\n    write(y);\n    log(\"done\");\n    cleanup();\n}\n";
    fs::write(dir.path().join("a.rs"), code).unwrap();
    fs::write(dir.path().join("b.rs"), code).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Json, gate()).unwrap();
}

#[test]
fn run_json_empty_dir() {
    let dir = tempfile::tempdir().unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Json, gate()).unwrap();
}

#[test]
fn test_file_rust() {
    assert!(!walk::is_test_file(Path::new("test.rs"))); // no _test suffix
}

#[test]
fn test_file_other_languages() {
    assert!(walk::is_test_file(Path::new("parser_test.exs")));
}

const DUP_CODE: &str = "fn process() {\n    let x = read();\n    let y = transform(x);\n    write(y);\n    log(\"done\");\n    cleanup();\n}\n";

fn gate() -> DupsGate {
    DupsGate::default()
}

fn gate_max_dups(n: usize) -> DupsGate {
    DupsGate {
        max_duplicates: Some(n),
        ..Default::default()
    }
}

fn gate_max_ratio(pct: f64) -> DupsGate {
    DupsGate {
        max_dup_ratio: Some(pct),
        ..Default::default()
    }
}

fn gate_fail_on_increase(git_ref: &str) -> DupsGate {
    DupsGate {
        fail_on_increase: Some(git_ref.to_owned()),
        ..Default::default()
    }
}

#[test]
fn max_duplicates_zero_passes_when_no_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("a.rs"),
        "fn foo() {\n    let x = 1;\n    let y = 2;\n    let z = x + y;\n    println!(\"{}\", z);\n    return z;\n}\n",
    )
    .unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Table, gate_max_dups(0)).unwrap();
}

#[test]
fn max_duplicates_limit_passes_when_within_limit() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("b.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    // 1 duplicate group found, limit is 5 — should pass
    run(&cfg, 6, false, false, OutputMode::Table, gate_max_dups(5)).unwrap();
}

#[test]
fn max_duplicates_error_message_contains_counts() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("b.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let err = run(&cfg, 6, false, false, OutputMode::Table, gate_max_dups(0)).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("quality gate failed"),
        "expected quality gate error, got: {msg}"
    );
    assert!(
        msg.contains("limit: 0"),
        "expected limit in message, got: {msg}"
    );
    assert!(
        msg.contains("duplicate groups"),
        "expected group count in message, got: {msg}"
    );
}

#[test]
fn max_dup_ratio_passes_when_no_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("a.rs"),
        "fn foo() {\n    let x = 1;\n    let y = 2;\n    let z = x + y;\n    println!(\"{}\", z);\n    return z;\n}\n",
    )
    .unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_max_ratio(0.0),
    )
    .unwrap();
}

#[test]
fn max_dup_ratio_passes_when_within_limit() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("b.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_max_ratio(100.0),
    )
    .unwrap();
}

#[test]
fn max_dup_ratio_error_message_shows_percentages() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("b.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let err = run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_max_ratio(1.0),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("quality gate failed"),
        "expected quality gate error, got: {msg}"
    );
    assert!(msg.contains('%'), "expected % in message, got: {msg}");
    assert!(
        msg.contains("limit of"),
        "expected limit in message, got: {msg}"
    );
}

#[test]
fn both_gates_checked_independently() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("b.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    // Group count passes (limit=100) but ratio fails (limit=1%)
    let g = DupsGate {
        max_duplicates: Some(100),
        max_dup_ratio: Some(1.0),
        ..Default::default()
    };
    let err = run(&cfg, 6, false, false, OutputMode::Table, g).unwrap_err();
    assert!(err.to_string().contains('%'), "ratio gate should trigger");
}

fn make_git_repo_with_files(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test").unwrap();
    config.set_str("user.email", "test@test.com").unwrap();

    let sig =
        git2::Signature::new("Test", "test@test.com", &git2::Time::new(1_700_000_000, 0)).unwrap();

    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }

    let mut index = repo.index().unwrap();
    for (name, _) in files {
        index.add_path(Path::new(name)).unwrap();
    }
    index.write().unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "init", &tree, &[])
        .unwrap();
    dir
}

#[test]
fn fail_on_increase_passes_when_duplication_decreased() {
    // HEAD has duplicates (high ratio); working tree adds a large block of unique
    // code so the ratio drops. Each function is fully distinct — no 6-line window
    // repeats, so the duplicate detector sees no new groups.
    let unique: String = (0..40)
        .map(|i| {
            format!(
                "fn unique_{i}(x{i}: i64, y{i}: i64) -> i64 {{\n    \
                 let a{i} = x{i} * {i} + y{i};\n    \
                 let b{i} = a{i} ^ (a{i} >> 3);\n    \
                 let c{i} = b{i}.wrapping_add({i} * 17);\n    \
                 let d{i} = c{i}.wrapping_mul(b{i} | 0x{i:04X});\n    \
                 d{i}.wrapping_sub(a{i})\n}}\n"
            )
        })
        .collect();
    let dir = make_git_repo_with_files(&[("a.rs", DUP_CODE), ("b.rs", DUP_CODE)]);
    fs::write(dir.path().join("extra.rs"), &unique).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let result = run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_fail_on_increase("HEAD"),
    );
    assert!(
        result.is_ok(),
        "decreased duplication should not trigger gate: {result:?}"
    );
}

#[test]
fn fail_on_increase_fails_when_duplication_increased() {
    // HEAD has zero duplication; working tree adds duplicates.
    let unique_a = "fn foo() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n    let w = 4;\n    let v = 5;\n}\n";
    let unique_b = "fn bar() {\n    let a = 10;\n    let b = 20;\n    let c = 30;\n    let d = 40;\n    let e = 50;\n}\n";
    let dir = make_git_repo_with_files(&[("a.rs", unique_a), ("b.rs", unique_b)]);
    fs::write(dir.path().join("dup1.rs"), DUP_CODE).unwrap();
    fs::write(dir.path().join("dup2.rs"), DUP_CODE).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let result = run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_fail_on_increase("HEAD"),
    );
    assert!(result.is_err(), "increased duplication should trigger gate");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("quality gate failed") && msg.contains("duplication increased"),
        "unexpected error message: {msg}"
    );
}

#[test]
fn run_short_format() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), "fn foo() { 1 }\n").unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Short, gate()).unwrap();
}

#[test]
fn run_terse_format() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.rs"), "fn foo() { 1 }\n").unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    run(&cfg, 6, false, false, OutputMode::Terse, gate()).unwrap();
}

#[test]
fn an_unchanged_tree_with_copies_in_a_submodule_passes_fail_on_increase() {
    let (dir, outer) = superproject(&[("main.rs", "fn main() {}\n")]);
    add_submodule(&outer, "lib", &[("a.rs", DUP_CODE), ("b.rs", DUP_CODE)]);
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let result = run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_fail_on_increase("HEAD"),
    );
    assert!(result.is_ok(), "nothing changed: {result:?}");
}

/// A file with no copies, tracked under a path `.gitignore` matches: read at
/// the ref alone it would lower the ratio there.
const UNCOPIED: &str = "fn other(a: u32) -> u32 {\n    let b = a + 1;\n    let c = b * 2;\n    let d = c - 3;\n    d / 4\n}\n";

/// Two Go files that share their imports and nothing else.
const IMPORTS: &str = "import (\n\t\"context\"\n\t\"time\"\n\n\t\"github.com/google/uuid\"\n\t\"example.com/app/internal/domain/ledger\"\n\t\"example.com/app/internal/domain/operation\"\n)\n";

fn go_files_sharing_imports(dir: &Path) {
    let a = format!("package a\n\n{IMPORTS}\nfunc Bounded() {{\n\tledger.Open()\n}}\n");
    let b = format!("package b\n\n{IMPORTS}\ntype Port interface {{\n\tFind() error\n}}\n");
    fs::write(dir.join("bounded.go"), a).unwrap();
    fs::write(dir.join("ports.go"), b).unwrap();
}

#[test]
fn shared_imports_are_no_duplicate() {
    let dir = tempfile::tempdir().unwrap();
    go_files_sharing_imports(dir.path());
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    assert_eq!(compute_metrics(&cfg, 6).duplicate_groups, 0);

    let cfg = WalkConfig {
        include_imports: true,
        ..cfg
    };
    assert_eq!(compute_metrics(&cfg, 6).duplicate_groups, 1);
}

#[test]
fn code_repeated_after_the_imports_is_still_a_duplicate() {
    let dir = tempfile::tempdir().unwrap();
    let source = format!("{IMPORTS}\n{}", DUP_CODE.replace("fn ", "func "));
    fs::write(dir.path().join("a.go"), &source).unwrap();
    fs::write(dir.path().join("b.go"), &source).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    assert_eq!(compute_metrics(&cfg, 6).duplicated_lines, 7);
}

#[test]
fn a_new_file_with_shared_imports_passes_fail_on_increase() {
    let a = format!("package a\n\n{IMPORTS}\nfunc A() {{}}\n");
    let dir = make_git_repo_with_files(&[("a.go", &a)]);
    let b = format!("package a\n\n{IMPORTS}\nfunc B() {{}}\n");
    fs::write(dir.path().join("b.go"), b).unwrap();
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let check = |cfg: &WalkConfig<'_>| {
        let gate = gate_fail_on_increase("HEAD");
        run(cfg, 6, false, false, OutputMode::Table, gate)
    };
    check(&cfg).unwrap();

    // Read with its imports, the new file is a copy on the working tree side.
    let cfg = WalkConfig {
        include_imports: true,
        ..cfg
    };
    assert!(check(&cfg).is_err());
}

#[test]
fn an_unchanged_tree_with_an_ignored_file_passes_fail_on_increase() {
    let (dir, _) = superproject(&[
        (".gitignore", "gen/\n"),
        ("a.rs", DUP_CODE),
        ("b.rs", DUP_CODE),
        ("gen/c.rs", UNCOPIED),
    ]);
    let filter = ExcludeFilter::default();
    let cfg = WalkConfig::new(dir.path(), false, &filter);
    let result = run(
        &cfg,
        6,
        false,
        false,
        OutputMode::Table,
        gate_fail_on_increase("HEAD"),
    );
    assert!(result.is_ok(), "nothing changed: {result:?}");
}
