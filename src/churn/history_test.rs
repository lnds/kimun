use super::*;

#[test]
fn fix_subjects() {
    for subject in [
        "fix",
        "fix: the crash",
        "fix!:",
        "FIX: uppercase",
        "  fix: leading whitespace",
        "fix the crash",
        "fixes the leak",
        "fixed the leak",
        "bugfix: memory",
        "hotfix(core)!: panic",
        "fix(core): scoped",
        "fix(core)!: scoped bang",
        "fix (core): spaced scope",
    ] {
        assert!(is_fix_subject(subject), "{subject}");
    }
}

#[test]
fn non_fix_subjects() {
    for subject in [
        "fixture: setup",
        "prefix: not a fix",
        "docs: fix the typo",
        "Revert \"fix: thing\"",
        "fixup! commit",
        "fixedness",
        "hot fixture",
        "refactor: cleanup",
        "fix(core) no colon",
        "fix(core)! no colon",
        "",
        "   ",
    ] {
        assert!(!is_fix_subject(subject), "{subject}");
    }
}

#[test]
fn window_boundaries() {
    let (begin, split, end) = (100, 200, 300);
    // (begin, split] is previous, (split, end] is recent.
    assert_eq!(window_of(99, begin, split, end), None);
    assert_eq!(
        window_of(100, begin, split, end),
        None,
        "begin itself is out"
    );
    assert_eq!(window_of(101, begin, split, end), Some(Window::Previous));
    assert_eq!(window_of(200, begin, split, end), Some(Window::Previous));
    assert_eq!(window_of(201, begin, split, end), Some(Window::Recent));
    assert_eq!(window_of(300, begin, split, end), Some(Window::Recent));
    assert_eq!(window_of(301, begin, split, end), None, "beyond end is out");
}
