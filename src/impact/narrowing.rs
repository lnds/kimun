//! What a change comes to in each changed file: the functions it affects,
//! or why every use of the file counts.

use std::path::Path;
use std::path::PathBuf;

use serde::Serialize;

use crate::deps::graph::{Narrowed, Unnarrowed};
use crate::git::{ChangeKind, FileDiffStat};

/// What a change comes to in one changed file: the public functions it
/// affects, or why they cannot be told and every use of the file counts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Narrowing {
    pub file: PathBuf,
    pub functions: Option<Vec<String>>,
    /// Why not, when `functions` is `None`.
    pub reason: Option<String>,
    /// The same why as a stable code, for tools that read the report: the
    /// words of `reason` may change, these do not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    /// The module attributes the change touches that functions read, each
    /// with those functions: why they are among `functions`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeRead>,
}

/// A module attribute a change touches, and the functions that read it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AttributeRead {
    pub name: String,
    pub read_by: Vec<String>,
}

/// Why every use of a changed file counts, as a code that stays the same
/// from release to release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    NewFile,
    Deleted,
    Language,
    NoLines,
    Outside,
    CompileTime,
    Unread,
    Routes,
}

/// Why the change described by `stat` cannot be narrowed, as a code and in
/// words.
fn cause_and_reason(stat: &FileDiffStat, why: &Unnarrowed) -> (Cause, String) {
    match stat.kind {
        ChangeKind::Added => return (Cause::NewFile, "new file".to_string()),
        ChangeKind::Deleted => return (Cause::Deleted, "deleted".to_string()),
        _ => {}
    }
    match why {
        Unnarrowed::Language => (
            Cause::Language,
            "its language does not tell functions".to_string(),
        ),
        Unnarrowed::NoLines => (Cause::NoLines, "no changed line is known".to_string()),
        Unnarrowed::Outside(line) => (
            Cause::Outside,
            format!("line {line} is outside every function"),
        ),
        Unnarrowed::CompileTime(line, name) => (
            Cause::CompileTime,
            format!("line {line} sets {name}, read when the module compiles"),
        ),
        Unnarrowed::Unread(line, name) => (
            Cause::Unread,
            format!("line {line} sets {name}, which no function reads"),
        ),
        Unnarrowed::Routes(line) => (
            Cause::Routes,
            format!("line {line} declares routes, read when the router compiles"),
        ),
    }
}

impl Narrowing {
    /// What the change described by `stat` comes to in `file`.
    pub fn of(file: &Path, stat: &FileDiffStat, told: &Result<Narrowed, Unnarrowed>) -> Self {
        match told {
            Ok(narrowed) => Narrowing {
                file: file.to_path_buf(),
                functions: Some(narrowed.functions.iter().cloned().collect()),
                reason: None,
                cause: None,
                attributes: narrowed
                    .attributes
                    .iter()
                    .map(|(name, by)| AttributeRead {
                        name: name.clone(),
                        read_by: by.iter().cloned().collect(),
                    })
                    .collect(),
            },
            Err(why) => {
                let (cause, reason) = cause_and_reason(stat, why);
                Narrowing {
                    file: file.to_path_buf(),
                    functions: None,
                    reason: Some(reason),
                    cause: Some(cause),
                    attributes: Vec::new(),
                }
            }
        }
    }
}
