//! CLI tests for `km deps --check`: the built binary on isolated
//! TypeScript fixtures, asserting exit codes, report content and the
//! errors an invalid policy or an incompatible option gives.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// A fixture where `src/core/a.ts` uses `src/shared/helper.ts`, which
/// uses `sim/fake.ts`: a two-hop path from core to sim.
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    };
    write(
        "src/core/a.ts",
        "import { h } from \"../shared/helper\";\nexport const a = h;\n",
    );
    write(
        "src/shared/helper.ts",
        "import { f } from \"../../sim/fake\";\nexport const h = f;\n",
    );
    write("sim/fake.ts", "export const f = 1;\n");
    dir
}

fn km(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_km"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// Write `policy` as a TOML file of its own directory — so the file itself
/// is never part of the analysed graph — and run `km deps --check` on it.
fn checked(dir: &Path, policy: &str, extra: &[&str]) -> Output {
    let pol = tempfile::tempdir().unwrap();
    let file = pol.path().join("policy.toml");
    fs::write(&file, policy).unwrap();
    let mut args = vec!["deps", "--check", file.to_str().unwrap()];
    args.extend_from_slice(extra);
    km(dir, &args)
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const TRANSITIVE: &str =
    "[[forbid]]\nname = \"no-sim\"\nfrom = \"src/core/**\"\nto = \"sim/**\"\ntransitive = true\n";
const DIRECT: &str = "[[forbid]]\nname = \"no-sim\"\nfrom = \"src/core/**\"\nto = \"sim/**\"\n";

#[test]
fn check_reports_the_chain_and_fails() {
    let dir = fixture();
    let out = checked(dir.path(), TRANSITIVE, &[]);
    assert!(!out.status.success(), "violations must fail the command");
    let table = stdout(&out);
    assert!(table.contains("no-sim"), "{table}");
    assert!(
        table.contains("src/core/a.ts -[load]-> src/shared/helper.ts -[load]-> sim/fake.ts"),
        "{table}"
    );
    assert!(
        stderr(&out).contains("dependency check failed"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn check_json_stays_parseable_on_a_violation() {
    let dir = fixture();
    let out = checked(dir.path(), TRANSITIVE, &["--format", "json"]);
    assert!(!out.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let violations = json["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0]["rule"], "no-sim");
    let chain = violations[0]["chain"].as_array().unwrap();
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0]["from"], "src/core/a.ts");
    assert_eq!(chain[0]["to"], "src/shared/helper.ts");
    assert_eq!(chain[0]["kind"], "load");
    assert_eq!(chain[1]["to"], "sim/fake.ts");
    assert_eq!(json["unresolved_count"], 0);
    assert_eq!(json["unsupported"].as_array().unwrap().len(), 0);
    assert!(stderr(&out).contains("dependency check failed"));
}

#[test]
fn check_json_counts_what_it_cannot_see() {
    // An import that resolves to nothing and a file of a language with no
    // extractor are counted, not checked: the JSON says how many.
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    };
    write("src/a.ts", "import \"./gone\";\nexport const a = 1;\n");
    write("src/b.ts", "export const b = 1;\n");
    write("config.toml", "answer = 42\n");
    let policy = "[[forbid]]\nname = \"no-b\"\nfrom = \"src/a.ts\"\nto = \"src/b.ts\"\n";

    let out = checked(dir.path(), policy, &["--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["violations"].as_array().unwrap().len(), 0);
    assert_eq!(json["unresolved_count"], 1);
    let unsupported = json["unsupported"].as_array().unwrap();
    assert_eq!(unsupported.len(), 1);
    assert_eq!(unsupported[0]["language"], "TOML");
    assert_eq!(unsupported[0]["files"], 1);
}

#[test]
fn check_passes_a_clean_graph() {
    let dir = fixture();
    // The reverse direction is not forbidden.
    let out = checked(
        dir.path(),
        "[[forbid]]\nname = \"no-core\"\nfrom = \"sim/**\"\nto = \"src/core/**\"\ntransitive = true\n",
        &[],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("no violations"), "{}", stdout(&out));
}

#[test]
fn direct_rule_needs_the_edge_transitive_the_chain() {
    let dir = fixture();
    let out = checked(dir.path(), DIRECT, &[]);
    assert!(out.status.success(), "a two-hop path is no direct edge");

    // A direct edge between the same globs is a violation either way.
    let out = checked(
        dir.path(),
        "[[forbid]]\nname = \"no-helper\"\nfrom = \"src/core/**\"\nto = \"src/shared/**\"\n",
        &[],
    );
    assert!(!out.status.success());
    assert!(stdout(&out).contains("src/core/a.ts"));
    assert!(stdout(&out).contains("src/shared/helper.ts"));
}

#[test]
fn check_rejects_incompatible_options() {
    let dir = fixture();
    for extra in [
        &["--top", "5"][..],
        &["--matrix"][..],
        &["--cycles-only"][..],
        &["--sort-by", "fan-in"][..],
        &["--list-excluded"][..],
    ] {
        let out = checked(dir.path(), DIRECT, extra);
        assert_eq!(out.status.code(), Some(2), "{extra:?}: {}", stderr(&out));
    }
}

#[test]
fn check_sees_only_the_files_the_walk_reads() {
    // Without --include-tests the files under test/ are not in the graph,
    // so a `to` glob naming them matches nothing: an error, not a pass.
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    };
    write("src/a.ts", "import \"../tests/fake\";\n");
    write("tests/fake.ts", "export const f = 1;\n");
    let policy = "[[forbid]]\nname = \"no-tests\"\nfrom = \"src/**\"\nto = \"tests/**\"\n";

    let out = checked(dir.path(), policy, &[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("no file"), "{}", stderr(&out));

    let out = checked(dir.path(), policy, &["--include-tests"]);
    assert!(!out.status.success(), "the edge is a violation now");
    assert!(stdout(&out).contains("tests/fake.ts"), "{}", stdout(&out));
}

#[test]
fn check_excluded_files_match_no_glob() {
    // --exclude-dir leaves sim/ out of the walk, so `to = "sim/**"` names
    // nothing: an error, not a silent pass.
    let dir = fixture();
    let out = checked(dir.path(), TRANSITIVE, &["--exclude-dir", "sim"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("no file"), "{}", stderr(&out));
}

#[test]
fn check_compact_formats() {
    let dir = fixture();
    let out = checked(dir.path(), TRANSITIVE, &["--format", "terse"]);
    assert!(!out.status.success());
    assert_eq!(stdout(&out).trim(), "1");

    let out = checked(dir.path(), TRANSITIVE, &["--format", "short"]);
    assert!(!out.status.success());
    let line = stdout(&out);
    assert!(
        line.starts_with("deps violations:1 unresolved:0 unsupported:0"),
        "{line}"
    );
}

#[test]
fn check_fails_on_a_bad_policy() {
    let dir = fixture();

    // Missing file.
    let out = km(dir.path(), &["deps", "--check", "no-such-policy.toml"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("cannot read policy"),
        "{}",
        stderr(&out)
    );

    // Malformed TOML, unknown field, empty rule set.
    for (policy, msg) in [
        ("this is not toml = [", "cannot parse policy"),
        ("forbid = []\nextra = 1\n", "unknown field"),
        ("forbid = []\n", "no [[forbid]]"),
    ] {
        let out = checked(dir.path(), policy, &[]);
        assert!(!out.status.success(), "{policy}");
        assert!(stderr(&out).contains(msg), "{policy}: {}", stderr(&out));
    }
}

#[test]
fn deps_without_check_is_unchanged() {
    let dir = fixture();
    let out = km(dir.path(), &["deps"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let table = stdout(&out);
    assert!(table.contains("Dependency Graph"), "{table}");
    assert!(table.contains("src"), "{table}");
    assert!(!table.contains("violation"), "{table}");
}
