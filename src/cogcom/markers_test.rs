use super::*;

#[test]
fn typescript_shares_javascript() {
    let js = cognitive_markers_for("JavaScript").unwrap();
    let ts = cognitive_markers_for("TypeScript").unwrap();
    assert_eq!(js.structural_keywords.len(), ts.structural_keywords.len());
}

#[test]
fn unknown_language_returns_none() {
    assert!(cognitive_markers_for("UnknownLang").is_none());
}

#[test]
fn all_supported_languages_have_markers() {
    let languages = [
        "Rust",
        "Python",
        "JavaScript",
        "TypeScript",
        "Java",
        "C#",
        "C",
        "C++",
        "Objective-C",
        "PHP",
        "Dart",
        "Go",
        "Ruby",
        "Kotlin",
        "Swift",
        "Scala",
        "Bourne Shell",
        "Bourne Again Shell",
        "Zsh",
        "Haskell",
        "Elixir",
        "Elixir Script",
        "Lua",
        "Perl",
        "Erlang",
        "OCaml",
        "F#",
        "R",
        "Julia",
        "Nim",
        "Zig",
        "Clojure",
        "Kaikai",
    ];
    for lang in &languages {
        assert!(
            cognitive_markers_for(lang).is_some(),
            "{lang} should have cognitive markers"
        );
    }
}

#[test]
fn kaikai_has_structural_and_boolean_keywords() {
    let m = cognitive_markers_for("Kaikai").unwrap();
    assert!(m.structural_keywords.contains(&"if"));
    assert!(m.structural_keywords.contains(&"match"));
    assert!(m.structural_keywords.contains(&"case"));
    assert!(m.structural_keywords.contains(&"when"));
    assert!(m.structural_keywords.contains(&"handle"));
    assert!(m.fundamental_keywords.contains(&"else"));
    assert!(m.boolean_operators.contains(&"and"));
    assert!(m.boolean_operators.contains(&"or"));
}

#[test]
fn python_uses_word_boolean_operators() {
    let m = cognitive_markers_for("Python").unwrap();
    assert!(m.boolean_operators.contains(&"and"));
    assert!(m.boolean_operators.contains(&"or"));
}

#[test]
fn jsx_is_measured_as_javascript() {
    assert!(cognitive_markers_for("JSX").is_some());
    assert!(crate::cycom::markers::markers_for("JSX").is_some());
}
