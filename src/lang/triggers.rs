//! The bytes at which something may open in the code of a language: a
//! literal, a comment, a pragma, a heredoc. Any other byte is plain code or
//! space, whatever surrounds it, so the classifier of lines runs over those
//! without asking what opens at each.

use super::language::LanguageSpec;
use super::literals::syntax::{Heredocs, Syntax};

/// The quotes, which open a literal or are read apart in every language.
const QUOTES: &[u8] = b"\"'`";

/// For each byte, whether something may open at it.
pub(super) struct Triggers([bool; 256]);

impl Triggers {
    /// The bytes that start what `fsm::step_normal` looks for in a language.
    /// A byte it reads something at and that is missing here is a line
    /// misread: the tests check every language against it.
    pub(super) fn of(spec: &LanguageSpec, syntax: &Syntax) -> Self {
        let literals: [(bool, &[u8]); 9] = [
            (true, QUOTES),
            (syntax.rust_raw, b"rbc"),
            (syntax.cpp_raw, b"RuUL"),
            (syntax.verbatim, b"@$"),
            (syntax.marks.sigils, b"~"),
            (syntax.marks.percent, b"%"),
            (syntax.char_codes, b"?"),
            (syntax.regex.is_some(), b"/"),
            (syntax.heredocs != Heredocs::None, b"<"),
        ];
        let mut opens = [false; 256];
        let written = literals.iter().filter(|(on, _)| *on);
        for byte in written.flat_map(|(_, bytes)| bytes.iter()) {
            opens[usize::from(*byte)] = true;
        }
        for marker in markers(spec) {
            match marker.as_bytes().first() {
                Some(byte) => opens[usize::from(*byte)] = true,
                // An empty marker opens anywhere.
                None => opens = [true; 256],
            }
        }
        Self(opens)
    }

    /// How many bytes at the start of `rest` open nothing, and whether any
    /// of them is code rather than space.
    pub(super) fn plain(&self, rest: &[u8]) -> (usize, bool) {
        let run = rest.iter().take_while(|b| !self.0[usize::from(**b)]);
        run.fold((0, false), |(width, code), byte| {
            (width + 1, code || !byte.is_ascii_whitespace())
        })
    }
}

/// What opens a comment, a documentation attribute or a pragma in a language.
fn markers(spec: &LanguageSpec) -> impl Iterator<Item = &'static str> {
    let blocks = spec
        .block_comment
        .into_iter()
        .chain(spec.other_block_comment)
        .chain(spec.pragma)
        .chain(spec.doc_attributes.iter().copied());
    blocks
        .map(|(open, _)| open)
        .chain(spec.line_comments.iter().copied())
}

#[cfg(test)]
#[path = "triggers_test.rs"]
mod tests;
