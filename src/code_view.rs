//! The view of a file that analyses of code read, shared by the measures
//! of one file.

use std::borrow::Cow;
use std::cell::OnceCell;

use crate::lang::counter::LineKind;
use crate::lang::language::LanguageSpec;
use crate::string_mask::code_view;

/// The lines of a file with their [`code_view`], read the first time a
/// measure asks for it and kept for the next: Halstead and the complexities
/// of one file read the same view.
pub struct CodeView<'a> {
    /// The lines as written.
    pub lines: &'a [String],
    kinds: &'a [LineKind],
    pub spec: &'a LanguageSpec,
    view: OnceCell<(Cow<'a, [String]>, Vec<LineKind>)>,
}

impl<'a> CodeView<'a> {
    pub fn of(lines: &'a [String], kinds: &'a [LineKind], spec: &'a LanguageSpec) -> Self {
        Self {
            lines,
            kinds,
            spec,
            view: OnceCell::new(),
        }
    }

    /// The lines and kinds of the view.
    pub fn read(&self) -> (&[String], &[LineKind]) {
        let view = || code_view(self.lines, self.kinds, self.spec);
        let (lines, kinds) = self.view.get_or_init(view);
        (lines, kinds)
    }
}

#[cfg(test)]
#[path = "code_view_test.rs"]
mod tests;
