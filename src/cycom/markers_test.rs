use super::*;

#[test]
fn shell_variants() {
    assert!(markers_for("Bourne Shell").is_some());
    assert!(markers_for("Bourne Again Shell").is_some());
    assert!(markers_for("Zsh").is_some());
}

#[test]
fn unknown_language_returns_none() {
    assert!(markers_for("Unknown").is_none());
    assert!(markers_for("Markdown").is_none());
    assert!(markers_for("TOML").is_none());
}

#[test]
fn kaikai_markers_present() {
    let m = markers_for("Kaikai").unwrap();
    assert_eq!(m.function_markers, &["fn "]);
    assert!(m.brace_scoped);
    assert!(m.keywords.contains(&"match"));
    assert!(m.keywords.contains(&"when"));
    assert!(m.keywords.contains(&"handle"));
    assert!(m.keywords.contains(&"and"));
    assert!(m.keywords.contains(&"or"));
}
