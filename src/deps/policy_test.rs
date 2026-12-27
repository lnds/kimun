use super::*;
use crate::walk::{ExcludeFilter, WalkConfig};
use std::fs;
use std::path::PathBuf;

/// Write `files` (path, text) into a temp dir and return it with the
/// dependency result of the whole directory.
fn analyzed(files: &[(&str, &str)]) -> (tempfile::TempDir, DepResult) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    let filter = ExcludeFilter::default();
    let result = {
        let cfg = WalkConfig::new(dir.path(), false, &filter);
        analyze(&cfg)
    };
    (dir, result)
}

/// Write `text` as a policy file and return its path.
fn policy_file(dir: &tempfile::TempDir, text: &str) -> PathBuf {
    let path = dir.path().join("policy.toml");
    fs::write(&path, text).unwrap();
    path
}

/// A small graph: `a.ts` uses `mid.ts`, `mid.ts` uses `target.ts`.
fn fixture() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "src/a.ts",
            "import { m } from \"./mid\";\nexport const a = m;\n",
        ),
        (
            "src/mid.ts",
            "import { t } from \"./target\";\nexport const m = t;\n",
        ),
        ("src/target.ts", "export const t = 1;\n"),
    ]
}

fn rule_policy(transitive: bool) -> String {
    format!(
        "[[forbid]]\nname = \"no-target\"\nfrom = \"src/a.ts\"\nto = \"src/target.ts\"\ntransitive = {transitive}\n"
    )
}

#[test]
fn direct_rule_reports_each_matching_edge_once() {
    let files = vec![
        ("src/a.ts", "import \"./b\";\nimport \"./c\";\n"),
        ("src/b.ts", "export const b = 1;\n"),
        ("src/c.ts", "export const c = 1;\n"),
    ];
    let policy = "[[forbid]]\nname = \"r\"\nfrom = \"src/a.ts\"\nto = \"src/*.ts\"\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 2, "one violation per matching edge");
    for v in &violations {
        assert_eq!(v.rule, "r");
        assert_eq!(v.chain.len(), 1);
        assert!(v.chain[0].from == "src/a.ts");
        assert!(matches!(v.chain[0].to.as_str(), "src/b.ts" | "src/c.ts"));
    }
}

#[test]
fn direct_rule_ignores_the_reverse_direction() {
    // The only edge between the two goes b -> a: nothing leads from a to b.
    let files = vec![
        ("src/a.ts", "export const a = 1;\n"),
        (
            "src/b.ts",
            "import { a } from \"./a\";\nexport const b = a;\n",
        ),
    ];
    for transitive in [false, true] {
        let policy = format!(
            "[[forbid]]\nname = \"rev\"\nfrom = \"src/a.ts\"\nto = \"src/b.ts\"\ntransitive = {transitive}\n"
        );
        let (dir, result) = analyzed(&files);
        let rules = load(&policy_file(&dir, &policy)).unwrap();
        let graph = Graph::of(&result).unwrap();
        assert!(
            check(&graph, &rules).unwrap().is_empty(),
            "transitive = {transitive}"
        );
    }
}

#[test]
fn direct_rule_ignores_an_indirect_path() {
    let policy = rule_policy(false);
    let (dir, result) = analyzed(&fixture());
    let rules = load(&policy_file(&dir, &policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert!(
        violations.is_empty(),
        "a.ts reaches target.ts only through mid.ts, not directly"
    );
}

#[test]
fn transitive_rule_reports_the_two_hop_chain() {
    let policy = rule_policy(true);
    let (dir, result) = analyzed(&fixture());
    let rules = load(&policy_file(&dir, &policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    let chain = &violations[0].chain;
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].from, "src/a.ts");
    assert_eq!(chain[0].to, "src/mid.ts");
    assert_eq!(chain[1].from, "src/mid.ts");
    assert_eq!(chain[1].to, "src/target.ts");
    assert!(chain.iter().all(|e| e.kind == "load"));
}

#[test]
fn transitive_rule_also_catches_a_direct_edge() {
    let policy = rule_policy(true);
    let files = vec![
        ("src/a.ts", "import \"./target\";\n"),
        ("src/target.ts", "export const t = 1;\n"),
    ];
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, &policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].chain.len(), 1);
}

#[test]
fn overlapping_selectors_still_need_a_real_edge() {
    // a.ts is both the source and the target but has no edge at all: no
    // violation, not even a zero-length one.
    let policy = "[[forbid]]\nname = \"overlap\"\nfrom = \"src/a.ts\"\nto = \"src/a.ts\"\ntransitive = true\n";
    let files = vec![("src/a.ts", "export const a = 1;\n")];
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    assert!(check(&graph, &rules).unwrap().is_empty());

    // a reaches itself only through b: the cycle is the violation.
    let files = vec![
        ("src/a.ts", "import \"./b\";\n"),
        ("src/b.ts", "import \"./a\";\n"),
    ];
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    let chain = &violations[0].chain;
    assert_eq!(chain.len(), 2, "a -> b -> a, no zero-length match");
    assert_eq!(chain[0].from, "src/a.ts");
    assert_eq!(chain[0].to, "src/b.ts");
    assert_eq!(chain[1].from, "src/b.ts");
    assert_eq!(chain[1].to, "src/a.ts");
}

#[test]
fn a_cycle_does_not_loop_the_chain() {
    let files = vec![
        ("src/a.ts", "import \"./b\";\n"),
        ("src/b.ts", "import \"./a\";\nimport \"./t\";\n"),
        ("src/t.ts", "export const t = 1;\n"),
    ];
    let policy =
        "[[forbid]]\nname = \"cyc\"\nfrom = \"src/a.ts\"\nto = \"src/t.ts\"\ntransitive = true\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    let chain = &violations[0].chain;
    assert_eq!(chain.len(), 2, "a -> b -> t, the cycle adds nothing");
    assert_eq!(chain[0].to, "src/b.ts");
    assert_eq!(chain[1].to, "src/t.ts");
}

#[test]
fn equal_length_chains_pick_the_first_path() {
    // a reaches the target through b and through c, both one hop away.
    let files = vec![
        ("src/a.ts", "import \"./b\";\nimport \"./c\";\n"),
        ("src/b.ts", "import \"./t\";\n"),
        ("src/c.ts", "import \"./t\";\n"),
        ("src/t.ts", "export const t = 1;\n"),
    ];
    let policy =
        "[[forbid]]\nname = \"tie\"\nfrom = \"src/a.ts\"\nto = \"src/t.ts\"\ntransitive = true\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].chain[0].to, "src/b.ts", "b sorts before c");
}

#[test]
fn the_nearer_chain_wins_whatever_the_names() {
    // a reaches t1 through zz (one hop) and t2 through am and deep (two);
    // "am" sorts before "zz" but its chain is longer.
    let files = vec![
        ("src/a.ts", "import \"./zz\";\nimport \"./am\";\n"),
        ("src/zz.ts", "import \"./t1\";\n"),
        ("src/am.ts", "import \"./deep\";\n"),
        ("src/deep.ts", "import \"./t2\";\n"),
        ("src/t1.ts", "export const t1 = 1;\n"),
        ("src/t2.ts", "export const t2 = 1;\n"),
    ];
    let policy =
        "[[forbid]]\nname = \"near\"\nfrom = \"src/a.ts\"\nto = \"src/t*.ts\"\ntransitive = true\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    let chain = &violations[0].chain;
    assert_eq!(chain.len(), 2);
    assert_eq!(
        chain[0].to, "src/zz.ts",
        "the shorter chain wins over the earlier name"
    );
    assert_eq!(chain[1].to, "src/t1.ts");
}

#[test]
fn edge_kinds_are_shown() {
    let files = vec![
        (
            "src/a.ts",
            "import type { T } from \"./types\";\nconst m = import(\"./mid\");\n",
        ),
        ("src/types.ts", "export type T = number;\n"),
        ("src/mid.ts", "import \"./target\";\n"),
        ("src/target.ts", "export const t = 1;\n"),
    ];
    let policy = "[[forbid]]\nname = \"kinds\"\nfrom = \"src/a.ts\"\nto = \"src/types.ts\"\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].chain[0].kind, "type");

    let policy = "[[forbid]]\nname = \"kinds2\"\nfrom = \"src/a.ts\"\nto = \"src/target.ts\"\ntransitive = true\n";
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].chain[0].kind, "deferred");
    assert_eq!(violations[0].chain[1].kind, "load");
}

#[test]
fn globs_respect_component_depth() {
    let files = vec![
        ("src/deep/nested/a.ts", "import \"../../target\";\n"),
        ("src/target.ts", "export const t = 1;\n"),
    ];
    // `*` does not cross a directory; `**` does.
    let policy = "[[forbid]]\nname = \"depth\"\nfrom = \"src/*/a.ts\"\nto = \"src/target.ts\"\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let err = check(&graph, &rules).unwrap_err();
    assert!(err.to_string().contains("from glob"), "{err}");

    let policy = "[[forbid]]\nname = \"depth\"\nfrom = \"src/**/a.ts\"\nto = \"src/target.ts\"\n";
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].chain[0].from, "src/deep/nested/a.ts");
}

#[test]
fn unmatched_endpoints_are_errors_not_passes() {
    let files = vec![("src/a.ts", "export const a = 1;\n")];
    let (dir, result) = analyzed(&files);
    let graph = Graph::of(&result).unwrap();

    for (from, to) in [("src/nope/**", "src/a.ts"), ("src/a.ts", "src/nope/**")] {
        let policy = format!("[[forbid]]\nname = \"gone\"\nfrom = \"{from}\"\nto = \"{to}\"\n");
        let rules = load(&policy_file(&dir, &policy)).unwrap();
        let err = check(&graph, &rules).unwrap_err().to_string();
        assert!(err.contains("gone"), "{err}");
        assert!(err.contains("no file"), "{err}");
    }
}

#[test]
fn policy_rejects_bad_input() {
    let dir = tempfile::tempdir().unwrap();

    // Missing file.
    assert!(load(&dir.path().join("none.toml")).is_err());

    // Malformed TOML.
    let bad = policy_file(&dir, "this is not toml = [");
    assert!(load(&bad).is_err());

    // Unknown field, top level and in a rule.
    let bad = policy_file(&dir, "forbid = []\nextra = 1\n");
    assert!(load(&bad).is_err());
    let bad = policy_file(
        &dir,
        "[[forbid]]\nname = \"r\"\nfrom = \"a\"\nto = \"b\"\nmaybe = true\n",
    );
    assert!(load(&bad).is_err());

    // Empty rule set.
    let bad = policy_file(&dir, "forbid = []\n");
    assert!(
        load(&bad)
            .unwrap_err()
            .to_string()
            .contains("no [[forbid]]")
    );

    // Duplicate names.
    let bad = policy_file(
        &dir,
        "[[forbid]]\nname = \"r\"\nfrom = \"a\"\nto = \"b\"\n[[forbid]]\nname = \"r\"\nfrom = \"c\"\nto = \"d\"\n",
    );
    assert!(load(&bad).unwrap_err().to_string().contains("twice"));

    // Blank name and empty globs.
    let bad = policy_file(
        &dir,
        "[[forbid]]\nname = \"  \"\nfrom = \"a\"\nto = \"b\"\n",
    );
    assert!(load(&bad).is_err());
    let bad = policy_file(&dir, "[[forbid]]\nname = \"r\"\nfrom = \"\"\nto = \"b\"\n");
    assert!(load(&bad).unwrap_err().to_string().contains("empty from"));

    // A glob that does not compile.
    let bad = policy_file(
        &dir,
        "[[forbid]]\nname = \"r\"\nfrom = \"[unclosed\"\nto = \"b\"\n",
    );
    assert!(
        load(&bad)
            .unwrap_err()
            .to_string()
            .contains("bad from glob")
    );
}

#[test]
fn rules_are_checked_in_config_order() {
    let files = vec![
        ("src/a.ts", "import \"./b\";\n"),
        ("src/b.ts", "import \"./c\";\n"),
        ("src/c.ts", "export const c = 1;\n"),
    ];
    let policy = "[[forbid]]\nname = \"first\"\nfrom = \"src/a.ts\"\nto = \"src/c.ts\"\ntransitive = true\n[[forbid]]\nname = \"second\"\nfrom = \"src/b.ts\"\nto = \"src/c.ts\"\n";
    let (dir, result) = analyzed(&files);
    let rules = load(&policy_file(&dir, policy)).unwrap();
    let graph = Graph::of(&result).unwrap();
    let violations = check(&graph, &rules).unwrap();
    assert_eq!(violations.len(), 2);
    assert_eq!(violations[0].rule, "first");
    assert_eq!(violations[1].rule, "second");
}
