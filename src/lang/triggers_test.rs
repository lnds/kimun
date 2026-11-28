use super::*;

use crate::lang::fsm::step_normal;
use crate::lang::language::languages;

/// What may follow a byte and change how it is read.
const SECOND: &str = "\"'`/<~%?@$#-{(*[!=|rRbuLwa1 ";

/// What a line may hold before and after the bytes tried.
const AROUND: [(&str, &str); 6] = [
    ("", ""),
    ("x", "a'"),
    (" ", "EOF"),
    ("= ", "\""),
    ("$", "/"),
    ("a ", "(x)]"),
];

/// Lines holding every printable byte before each of `SECOND`, alone and
/// in a line.
fn lines() -> Vec<String> {
    let first = (b' '..=b'~').map(char::from);
    first
        .flat_map(|a| SECOND.chars().map(move |b| format!("{a}{b}")))
        .flat_map(|pair| AROUND.map(|(before, after)| format!("{before}{pair}{after}")))
        .collect()
}

/// The positions of `line` at which `triggers` say nothing opens, and
/// `step_normal` reads something.
fn misread(line: &str, spec: &LanguageSpec, syntax: &Syntax, triggers: &Triggers) -> Vec<usize> {
    let bytes = line.as_bytes();
    let plain = |at: &usize| triggers.plain(&bytes[*at..=*at]).0 == 1;
    let opens = |at: &usize| {
        let step = step_normal(&bytes[*at..], spec, syntax, bytes, *at);
        step.advance != 1
            || step.new_state.is_some()
            || step.has_comment
            || step.break_line
            || step.heredoc.is_some()
            || step.has_code == bytes[*at].is_ascii_whitespace()
    };
    (0..bytes.len()).filter(plain).filter(opens).collect()
}

#[test]
fn nothing_opens_at_a_byte_that_is_no_trigger_in_any_language() {
    let lines = lines();
    for spec in languages() {
        let syntax = Syntax::of(spec);
        let triggers = Triggers::of(spec, &syntax);
        for line in &lines {
            let at = misread(line, spec, &syntax, &triggers);
            assert!(at.is_empty(), "{}: {line:?} at {at:?}", spec.name);
        }
    }
}

#[test]
fn nothing_opens_at_a_byte_that_is_no_trigger_in_the_sources_of_this_crate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lang");
    let sources = std::fs::read_dir(root).unwrap().flatten();
    let texts: Vec<String> = sources
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .collect();
    for spec in languages() {
        let syntax = Syntax::of(spec);
        let triggers = Triggers::of(spec, &syntax);
        for line in texts.iter().flat_map(|text| text.lines()) {
            let at = misread(line, spec, &syntax, &triggers);
            assert!(at.is_empty(), "{}: {line:?} at {at:?}", spec.name);
        }
    }
}

#[test]
fn a_run_of_plain_bytes_ends_where_something_may_open() {
    let spec = languages().iter().find(|l| l.name == "Rust").unwrap();
    let triggers = Triggers::of(spec, &Syntax::of(spec));
    assert_eq!(triggers.plain(b"  let x = 1; // one"), (13, true));
    assert_eq!(triggers.plain(b"   \t"), (4, false));
    assert_eq!(triggers.plain(b"\"text\""), (0, false));
    assert_eq!(triggers.plain(b""), (0, false));
    assert_eq!(triggers.plain("  ñ \"".as_bytes()), (5, true));
}

#[test]
fn what_a_language_writes_is_a_trigger_in_it_alone() {
    let plain = |name: &str, text: &str| {
        let spec = languages().iter().find(|l| l.name == name).unwrap();
        Triggers::of(spec, &Syntax::of(spec))
            .plain(text.as_bytes())
            .0
    };
    assert_eq!(plain("C", "a < b ~ c % d"), 13);
    assert_eq!(plain("Ruby", "a % d"), 2);
    assert_eq!(plain("Ruby", "a << d"), 2);
    assert_eq!(plain("Elixir", "a ~r/x/"), 2);
    assert_eq!(plain("Python", "a # b"), 2);
    assert_eq!(plain("C", "a # b / c"), 6);
}
