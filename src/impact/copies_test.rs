use super::*;
use crate::git::ChangeKind;

fn change(path: &str, lines: &[usize], removed: &[&str], inserted: &[&str]) -> FileDiffStat {
    // One hunk at the first line given: what it deletes and what it adds
    // start there, in the file before and after.
    let from = lines.first().copied().unwrap_or(1);
    FileDiffStat {
        path: PathBuf::from(path),
        old_path: Some(PathBuf::from(path)),
        kind: ChangeKind::Modified,
        added: inserted.len(),
        deleted: removed.len(),
        lines: lines.to_vec(),
        old_lines: lines.to_vec(),
        probe: Vec::new(),
        removed: removed.iter().map(|l| l.to_string()).collect(),
        inserted: inserted.iter().map(|l| l.to_string()).collect(),
        removed_at: (from..from + removed.len()).collect(),
        inserted_at: (from..from + inserted.len()).collect(),
    }
}

fn files(list: &[(&str, &str)]) -> Vec<(PathBuf, String)> {
    list.iter()
        .map(|(p, t)| (PathBuf::from(p), t.to_string()))
        .collect()
}

#[test]
fn literals_are_strings_atoms_and_numbers_that_tell() {
    assert_eq!(
        literals(r#"  @valid ["CL", "PE", 'MX', :pending, 2024, 1, "a", true, "x#{y}"]"#),
        ["CL", "PE", "MX", "pending", "2024"]
    );
    // Keywords, type annotations, apostrophes and names with digits are no values.
    assert!(literals("  key: value, x :: integer, don't v2").is_empty());
    assert_eq!(literals(r#""say \"hi\"""#), [r#"say "hi""#]);
    assert_eq!(literals("@codes ~w(CL PE)a"), ["CL", "PE"]);
    assert_eq!(literals(r#"["??", "->", ".tf"]"#), [".tf"]);
}

const GEO: &str =
    "defmodule Geo.Countries do\n  @valid [\"CL\", \"CO\", \"MX\", \"PE\", \"US\"]\nend\n";

fn geo_change() -> FileDiffStat {
    change(
        "apps/geo/lib/countries.ex",
        &[2],
        &["  @valid [\"CL\", \"CO\", \"MX\", \"PE\"]"],
        &["  @valid [\"CL\", \"CO\", \"MX\", \"PE\", \"US\"]"],
    )
}

#[test]
fn a_value_added_to_a_group_is_an_edit_of_it() {
    let edits = edits(&geo_change(), GEO);
    assert_eq!(edits.len(), 1);
    let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(edits[0].before, set(&["CL", "CO", "MX", "PE"]));
    assert_eq!(edits[0].added, set(&["US"]));
    assert!(edits[0].dropped.is_empty());
    assert_eq!(edits[0].line, 2);
}

#[test]
fn a_group_over_several_lines_counts_whole() {
    let head = "VALID = [\n    \"CL\",\n    \"CO\",\n    \"MX\",\n    \"AR\",\n]\n";
    // "PE" became "AR".
    let stat = change("geo.py", &[5], &["    \"PE\","], &["    \"AR\","]);
    let edits = edits(&stat, head);
    assert_eq!(edits.len(), 1);
    assert!(edits[0].before.contains("PE") && !edits[0].before.contains("AR"));
    assert_eq!(edits[0].dropped.iter().collect::<Vec<_>>(), ["PE"]);
}

#[test]
fn a_value_dropped_from_one_group_is_not_dropped_from_another() {
    let head = "@a [\"CL\", \"CO\", \"MX\"]\nx = 1\n@b [\"AR\", \"BO\", \"BR\", \"US\"]\n";
    // "PE" left @a on line 1, "US" joined @b on line 3.
    let mut stat = change(
        "geo.ex",
        &[1, 3],
        &[
            "@a [\"CL\", \"CO\", \"MX\", \"PE\"]",
            "@b [\"AR\", \"BO\", \"BR\"]",
        ],
        &[
            "@a [\"CL\", \"CO\", \"MX\"]",
            "@b [\"AR\", \"BO\", \"BR\", \"US\"]",
        ],
    );
    stat.removed_at = vec![1, 3];
    stat.inserted_at = vec![1, 3];
    let edits = edits(&stat, head);
    let by_line = |line: usize| {
        edits
            .iter()
            .find(|e| e.line == line)
            .expect("an edit there")
    };
    assert_eq!(
        by_line(1).dropped.iter().collect::<Vec<_>>(),
        ["PE"],
        "PE left @a"
    );
    assert!(by_line(3).dropped.is_empty(), "nothing left @b");
    assert!(!by_line(3).before.contains("PE"), "@b never held PE");
}

#[test]
fn small_groups_and_unchanged_values_make_no_edit() {
    let message = change(
        "a.ex",
        &[1],
        &["log(\"Failed\")"],
        &["log(\"Failed again\")"],
    );
    assert!(edits(&message, "log(\"Failed again\")\n").is_empty());
    // The same values written another way.
    let reflowed = change(
        "a.ex",
        &[1],
        &["[\"CL\", \"CO\",", "\"MX\"]"],
        &["[\"CL\", \"CO\", \"MX\"]"],
    );
    assert!(edits(&reflowed, "[\"CL\", \"CO\", \"MX\"]\n").is_empty());
}

#[test]
fn a_comment_holds_no_values() {
    let head = "# retry after 30, 60 and 120\n@codes [\"CL\", \"CO\", \"MX\", \"PE\"]\n";
    let found = groups(Path::new("a.ex"), head);
    assert_eq!(found.len(), 1, "the comment makes no group of its own");
    assert_eq!(
        found[0].first, 2,
        "the group starts at the list, not the comment"
    );
    assert!(
        !found[0].values.contains("30"),
        "a number in a comment is no value"
    );
}

#[test]
fn a_moved_reference_in_a_catalog_makes_no_edit() {
    // gettext writes where each message is used as comments: `#: file:line`.
    let head = "#: lib/a.ex:12\n#: lib/b.ex:30\n#: lib/c.ex:439\nmsgid \"Country\"\nmsgstr \"\"\n";
    let moved = change(
        "priv/gettext/default.pot",
        &[3],
        &["#: lib/c.ex:422"],
        &["#: lib/c.ex:439"],
    );
    assert!(
        edits(&moved, head).is_empty(),
        "a line number in a reference is no value of the catalog"
    );
}

#[test]
fn a_copy_left_behind_is_found_and_a_comment_ties_it() {
    let edits = edits(&geo_change(), GEO);
    let others = files(&[
        (
            "apps/billing/lib/codes.ex",
            "defmodule Billing.Codes do\n  # Mirrors Geo.Countries, keep in sync.\n  @codes ~w(CL CO MX PE)a\n  @codes2 [:CL, :CO, :MX, :PE]\nend\n",
        ),
        (
            "apps/web/assets/countries.js",
            "export const COUNTRIES = ['CL', 'CO', 'MX', 'PE'];\n",
        ),
        // Already updated.
        (
            "apps/api/countries.py",
            "COUNTRIES = ['CL', 'CO', 'MX', 'PE', 'US']\n",
        ),
        // Too few values in common.
        (
            "apps/x/other.ex",
            "@codes [\"CL\", \"AR\", \"BR\", \"UY\"]\n",
        ),
    ]);
    let found = copies(&edits, &others);
    let summary: Vec<(&str, usize, bool)> = found
        .iter()
        .map(|c| (c.file.to_str().unwrap(), c.line, c.mentions))
        .collect();
    assert_eq!(
        summary,
        [
            ("apps/billing/lib/codes.ex", 3, true),
            ("apps/web/assets/countries.js", 1, false),
        ]
    );
    assert_eq!(found[0].missing, ["US"]);
    assert_eq!(found[0].matched, ["CL", "CO", "MX", "PE"]);
    assert_eq!(found[0].of, PathBuf::from("apps/geo/lib/countries.ex"));
}

#[test]
fn a_copy_that_still_holds_a_dropped_value_is_behind() {
    let head = "STATES = [:draft, :sent, :paid]\n";
    let stat = change(
        "lib/order.ex",
        &[1],
        &["STATES = [:draft, :sent, :paid, :void]"],
        &["STATES = [:draft, :sent, :paid]"],
    );
    let edits = edits(&stat, head);
    let found = copies(
        &edits,
        &files(&[
            (
                "web/order.ts",
                "const STATES = ['draft', 'sent', 'paid', 'void'];\n",
            ),
            ("web/done.ts", "const STATES = ['draft', 'sent', 'paid'];\n"),
        ]),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].file, PathBuf::from("web/order.ts"));
    assert_eq!(found[0].kept, ["void"]);
    assert!(found[0].missing.is_empty());
}

#[test]
fn the_block_names_each_copy_and_what_it_lacks() {
    let edits = edits(&geo_change(), GEO);
    let found = copies(
        &edits,
        &files(&[(
            "apps/billing/lib/codes.ex",
            "# Keep in sync with countries.ex\n@codes [\"CL\", \"CO\", \"MX\", \"PE\"]\n",
        )]),
    );
    assert_eq!(
        crate::impact::copies_report::render(&found)[2..4],
        [
            " apps/billing/lib/codes.ex:2  4 of 5 values of apps/geo/lib/countries.ex:2, says it mirrors it",
            "            lacks US",
        ]
    );
    assert!(crate::impact::copies_report::render(&[]).is_empty());
}

#[test]
fn a_group_with_fewer_values_than_a_copy_needs_is_none() {
    // Ten values before the change: a copy must share six of them.
    let values = ["AR", "BO", "BR", "CL", "CO", "EC", "MX", "PE", "PY", "UY"];
    let edit = Edit {
        file: PathBuf::from("geo.ex"),
        line: 1,
        before: values.iter().map(|v| v.to_string()).collect(),
        added: BTreeSet::from(["US".to_string()]),
        dropped: BTreeSet::new(),
        names: Vec::new(),
    };
    // Five values, all of them in `before` and none of them "US".
    let others = files(&[(
        "other.ex",
        "@codes [\"AR\", \"BO\", \"BR\", \"CL\", \"CO\"]\n",
    )]);
    assert!(
        copies(&[edit], &others).is_empty(),
        "five shared values are short of six"
    );
}

#[test]
fn three_values_shared_with_a_larger_group_are_chance() {
    // Two tests that build a file the same way: "a.rs", "Rust" and 90 are
    // what fixtures hold, not a list kept in step.
    let edit = edit_of(
        "src/knowledge/analyzer_test.rs",
        &["100", "90", "Alice", "Rust", "a.rs"],
        &["alice@x.com"],
    );
    let fixture = files(&[(
        "src/age/analyzer_test.rs",
        "let f = classify(PathBuf::from(\"a.rs\"), \"Rust\", NOW - 90 * DAY, NOW);\n",
    )]);
    assert!(
        copies(std::slice::from_ref(&edit), &fixture).is_empty(),
        "three of five values are short of four"
    );

    let copy = files(&[(
        "src/other_test.rs",
        "let b = make_blame(\"Alice\", \"a.rs\", \"Rust\", 90);\n",
    )]);
    let found = copies(&[edit], &copy);
    assert_eq!(found.len(), 1, "four of five are a copy");
    assert_eq!(found[0].matched, ["90", "Alice", "Rust", "a.rs"]);
}

#[test]
fn a_group_of_three_values_is_copied_only_whole() {
    let edit = edit_of("states.ex", &["pending", "paid", "void"], &["refunded"]);
    let others = files(&[
        ("whole.ex", "@states [:pending, :paid, :void]\n"),
        ("part.ex", "@states [:pending, :paid, :sent]\n"),
    ]);
    let found = copies(&[edit], &others);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].file, PathBuf::from("whole.ex"));
}

fn edit_of(file: &str, before: &[&str], added: &[&str]) -> Edit {
    Edit {
        file: PathBuf::from(file),
        line: 1,
        before: before.iter().map(|v| v.to_string()).collect(),
        added: added.iter().map(|v| v.to_string()).collect(),
        dropped: BTreeSet::new(),
        names: Vec::new(),
    }
}

#[test]
fn a_file_is_read_for_groups_only_when_it_holds_enough_values_of_an_edit() {
    let edits = [
        edit_of("geo.ex", &["AR", "BO", "CL", "CO", "PE"], &["US"]),
        edit_of("states.ex", &["pending", "paid", "void"], &["refunded"]),
    ];
    let index = Index::new(&edits);
    assert!(
        index.may_hold_copy("@a [\"AR\", \"BO\"]\n\n@b [\"CL\", \"CO\"]\n"),
        "four of five, over two groups: a group may hold them all"
    );
    assert!(
        !index.may_hold_copy("@a [\"AR\", \"BO\", \"CL\"]\n"),
        "three of five are too few"
    );
    assert!(
        !index.may_hold_copy("@a [\"AR\", \"AR\", \"BO\", \"paid\", \"void\"]\n"),
        "a value written twice is one value, and two of each edit are too few"
    );
    assert!(!index.may_hold_copy("def run, do: :ok\n"));
}

#[test]
fn a_group_is_compared_with_the_edits_it_holds_enough_values_of() {
    let edits = [
        edit_of("geo.ex", &["AR", "BO", "CL", "CO", "PE"], &["US"]),
        edit_of("states.ex", &["pending", "paid", "void"], &["refunded"]),
        edit_of("andes.ex", &["BO", "CL", "PE"], &["EC"]),
    ];
    let index = Index::new(&edits);
    let values =
        |list: &[&str]| -> BTreeSet<String> { list.iter().map(|v| v.to_string()).collect() };
    let of = |list: &[&str]| -> Vec<PathBuf> {
        let candidates = index.candidates(&values(list));
        candidates.into_iter().map(|e| e.file.clone()).collect()
    };
    assert_eq!(
        of(&["PE", "CL", "BO", "CO"]),
        [PathBuf::from("geo.ex"), PathBuf::from("andes.ex")],
        "in the order of the edits"
    );
    assert_eq!(
        of(&["PE", "CL", "BO", "XX"]),
        [PathBuf::from("andes.ex")],
        "three of the five of geo.ex are too few, the three of andes.ex are all it holds"
    );
    assert_eq!(
        of(&["pending", "paid", "void", "AR"]),
        [PathBuf::from("states.ex")]
    );
    assert!(of(&["AR", "BO", "paid"]).is_empty());
}

#[test]
fn copies_of_several_edits_come_from_the_files_that_hold_them() {
    let edits = [
        edit_of("geo.ex", &["AR", "BO", "CL", "CO", "PE"], &["US"]),
        edit_of("states.ex", &["pending", "paid", "void"], &["refunded"]),
    ];
    let others = files(&[
        ("a.ex", "@codes [\"AR\", \"BO\", \"CL\", \"CO\"]\n"),
        ("b.ex", "@none [\"AR\", \"paid\"]\n"),
        ("c.ex", "@states [:pending, :paid, :void]\n"),
    ]);
    let found = copies(&edits, &others);
    let pairs: Vec<(&Path, &Path)> = found
        .iter()
        .map(|c| (c.file.as_path(), c.of.as_path()))
        .collect();
    assert_eq!(
        pairs,
        [
            (Path::new("a.ex"), Path::new("geo.ex")),
            (Path::new("c.ex"), Path::new("states.ex")),
        ]
    );
}
