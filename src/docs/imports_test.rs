use super::*;

fn expand(pages: &[(&str, &str)]) -> Expansion {
    let mut catalog = Catalog::default();
    for (file, text) in pages {
        if *file == "CLAUDE.md" {
            catalog.include(Path::new(file));
            catalog.instruction(Path::new(file), text);
        } else {
            catalog.seed(Path::new(file), text);
        }
    }
    catalog.expand(
        Path::new("__in_memory_test_root__"),
        vec!["CLAUDE.md".into()],
    )
}

#[test]
fn only_imports_in_prose() {
    let result = expand(&[
        (
            "CLAUDE.md",
            concat!(
                "---\nname: @front.md\n---\n",
                "See @shared\\ guide.md. Also a@b.md and `@inline.md`.\n",
                "~~~txt\n@fenced.md\n~~~\n",
                "````\n```\n@still-code.md\n````\n",
                "<!-- @hidden.md --> @\"quoted.md\" \\@literal.md\n"
            ),
        ),
        ("shared guide.md", "abcdé"),
    ]);
    assert_eq!(result.imported_tokens, 2);
    assert!(result.import_warnings.is_empty(), "{result:?}");
}

#[test]
fn repeated_paths_are_counted_once_and_cycles_are_explained() {
    let result = expand(&[
        ("CLAUDE.md", "@a/b.md @./c.md"),
        ("a/b.md", "@../c.md"),
        ("c.md", "@CLAUDE.md"),
    ]);
    assert_eq!(result.imported_tokens, 5);
    assert_eq!(result.imported_files.len(), 2);
    assert_eq!(result.import_warnings.first().unwrap().reason, "cycle");
}

#[test]
fn four_hops_and_an_independent_shorter_path() {
    let mut chain = [
        ("CLAUDE.md", "@a.md"),
        ("a.md", "@b.md"),
        ("b.md", "@c.md"),
        ("c.md", "@d.md"),
        ("d.md", "@e.md"),
        ("e.md", "end"),
    ];
    let result = expand(&chain);
    assert_eq!(result.imported_files.len(), 4);
    assert_eq!(
        result.import_warnings.first().unwrap().reason,
        "depth-limit"
    );
    chain[0].1 = "@a.md @d.md";
    let shorter = expand(&chain);
    assert_eq!(shorter.imported_files.len(), 5);
    assert!(shorter.import_warnings.is_empty());
    chain[0].1 = "@d.md @a.md";
    assert_eq!(expand(&chain), shorter);
    for links in ["@a.md @e.md", "@e.md @a.md"] {
        chain[0].1 = links;
        assert!(expand(&chain).import_warnings.is_empty());
    }
}

#[test]
fn absolute_and_parent_paths_cannot_alias_a_local_page() {
    assert_eq!(target(Path::new("CLAUDE.md"), "~/guide.md"), None);
    let result = expand(&[
        ("CLAUDE.md", "@/local.md\n@../local.md\n@missing.md"),
        ("local.md", "ignored"),
    ]);
    assert_eq!(result.imported_tokens, 0);
    let reasons: Vec<_> = result.import_warnings.iter().map(|w| w.reason).collect();
    assert_eq!(
        reasons,
        ["outside-root", "outside-root", "missing-or-excluded"]
    );
}

#[test]
fn prose_can_enclose_a_mention_in_parentheses() {
    let result = expand(&[
        (
            "CLAUDE.md",
            "Rules (@AGENTS.md). Also user@example.md and `(@code.md)`.",
        ),
        ("AGENTS.md", "guide"),
    ]);
    assert_eq!(result.imported_tokens, 2);
    assert!(result.import_warnings.is_empty());
}

#[test]
fn prose_tokens_do_not_warn_at_any_depth() {
    let prose = "Use @types/node, @pytest.fixture, @/components/Button, \
                 @https://example.com/guide.md and @std::path.";
    let result = expand(&[
        ("CLAUDE.md", &format!("{prose}\n@a.md")),
        ("a.md", "@b.md"),
        ("b.md", "@c.md"),
        ("c.md", "@d.md"),
        ("d.md", prose),
    ]);
    assert_eq!(result.imported_files.len(), 4);
    assert!(result.import_warnings.is_empty(), "{result:?}");
}

#[test]
fn non_markdown_files_are_measured_without_scanning_nested_mentions() {
    let result = expand(&[
        ("CLAUDE.md", "@package.json"),
        (
            "package.json",
            r#"{"dependencies":{"@types/node":"^20","@missing.md":"1.0"}}"#,
        ),
    ]);
    assert_eq!(
        result.imported_files,
        [PathBuf::from("package.json")].into()
    );
    assert!(result.imported_tokens > 0);
    assert!(result.import_warnings.is_empty(), "{result:?}");
}
