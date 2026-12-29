use super::*;

#[test]
fn dispatcher_routes_each_language_to_its_extractor() {
    let cases = [
        ("pkg/a.py", "Python", "from .foo import bar\n", ".foo:bar"),
        (
            "src/a.js",
            "JavaScript",
            "import a from './foo';\n",
            "./foo",
        ),
        (
            "src/a.ts",
            "TypeScript",
            "import a from './foo';\n",
            "./foo",
        ),
        ("src/a.jsx", "JSX", "import a from './foo';\n", "./foo"),
        ("main.go", "Go", "import \"fmt\"\n", "fmt"),
    ];
    for (_, language, source, expected) in cases {
        let result = extract_imports(language, source);
        assert_eq!(result, vec![expected], "{language}");
    }
}

#[test]
fn supported_languages() {
    for lang in [
        "Rust",
        "Python",
        "TypeScript",
        "JSX",
        "Go",
        "Kaikai",
        "C",
        "C++",
        "Java",
    ] {
        assert!(is_supported(lang), "{lang} should be supported");
    }
    for lang in ["Bash", "TOML", "Kotlin"] {
        assert!(!is_supported(lang), "{lang} should not be supported");
    }
}
