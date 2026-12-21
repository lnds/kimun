//! Import declarations: the lines that name what a file uses.
//!
//! Files that need the same modules write the same lines, which repeats no
//! logic, so duplicate detection leaves them out. Declarations are read on the
//! code of each line, so one quoted in a string or a comment counts for
//! nothing.

use crate::code_text;
use crate::lang::counter::LineKind;
use crate::lang::language::LanguageSpec;

/// The languages whose import declarations are told apart.
#[derive(Clone, Copy)]
enum Imports {
    Go,
    Rust,
    Jvm,
    Python,
    JavaScript,
}

impl Imports {
    fn of(spec: &LanguageSpec) -> Option<Self> {
        match spec.name {
            "Go" => Some(Self::Go),
            "Rust" => Some(Self::Rust),
            "Java" | "Kotlin" => Some(Self::Jvm),
            "Python" => Some(Self::Python),
            "JavaScript" | "JSX" | "TypeScript" => Some(Self::JavaScript),
            _ => None,
        }
    }

    /// Whether a line of code starts an import declaration.
    fn opens(self, code: &str) -> bool {
        match self {
            Self::Go => after_word(code, "import").is_some_and(|rest| {
                rest.starts_with(['(', '"', '`', '.', '_']) || starts_name(rest)
            }),
            Self::Rust => {
                let code = without_visibility(code);
                after_word(code, "use").is_some_and(|rest| !rest.starts_with(['<', '=', '(']))
                    || code.starts_with("extern crate ")
            }
            Self::Jvm => after_word(code, "import").is_some_and(starts_name),
            Self::Python => {
                after_word(code, "import").is_some_and(starts_name)
                    || after_word(code, "from")
                        .is_some_and(|rest| rest.contains(" import") || rest.ends_with('\\'))
            }
            // `import(…)` and `import.meta` are expressions.
            Self::JavaScript => after_word(code, "import")
                .is_some_and(|rest| rest.starts_with(['{', '*', '"', '\'']) || starts_name(rest)),
        }
    }

    /// Whether a declaration goes on after the line `code`, given the
    /// brackets it has left `open` and the line of code that follows.
    fn goes_on(self, code: &str, open: usize, next: &str) -> bool {
        match self {
            Self::Go => open > 0,
            Self::Rust => !code.contains(';'),
            Self::Jvm => false,
            Self::Python => open > 0 || code.ends_with('\\'),
            Self::JavaScript => {
                let ended = code.contains([';', '"', '\'']);
                let unfinished = code.ends_with(',')
                    || ["import", "type", "from"]
                        .iter()
                        .any(|word| code.ends_with(word))
                    || after_word(next, "from").is_some();
                open > 0 || (!ended && unfinished)
            }
        }
    }
}

/// What follows `word` when `code` starts with it as a whole word.
fn after_word<'a>(code: &'a str, word: &str) -> Option<&'a str> {
    let rest = code.strip_prefix(word)?;
    let joined = rest.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$');
    (!joined).then(|| rest.trim_start())
}

fn starts_name(rest: &str) -> bool {
    rest.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$')
}

/// `code` without a leading `pub` or `pub(…)`.
fn without_visibility(code: &str) -> &str {
    let Some(rest) = after_word(code, "pub") else {
        return code;
    };
    match rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((_, after)) => after.trim_start(),
        None => rest,
    }
}

/// The brackets left open after `code`, starting from `open`.
fn open_brackets(code: &str, open: usize) -> usize {
    code.chars().fold(open, |open, c| match c {
        '(' | '{' | '[' => open + 1,
        ')' | '}' | ']' => open.saturating_sub(1),
        _ => open,
    })
}

/// `kinds` with the lines of import declarations turned into blanks, so that
/// an analysis of code lines skips them.
pub fn without_imports(lines: &[String], kinds: &[LineKind], spec: &LanguageSpec) -> Vec<LineKind> {
    let mut kinds = kinds.to_vec();
    let Some(imports) = Imports::of(spec) else {
        return kinds;
    };
    let read = code_text::read(lines, spec);
    let code: Vec<(usize, &str)> = read
        .iter()
        .enumerate()
        .filter(|(i, _)| kinds.get(*i) == Some(&LineKind::Code))
        .map(|(i, line)| (i, line.text.trim()))
        .collect();

    let mut inside = false;
    let mut open = 0;
    for (at, &(i, text)) in code.iter().enumerate() {
        if !inside && !imports.opens(text) {
            continue;
        }
        kinds[i] = LineKind::Blank;
        open = open_brackets(text, open);
        let next = code.get(at + 1).map_or("", |&(_, next)| next);
        inside = imports.goes_on(text, open, next);
        if !inside {
            open = 0;
        }
    }
    kinds
}

#[cfg(test)]
#[path = "imports_test.rs"]
mod tests;
