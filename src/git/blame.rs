//! Blame: who last changed each line of a file.
//!
//! `git blame` is run when the `git` program is there: it skips changes of
//! whitespace (`-w`), follows lines moved within a file (`-M`) or from the
//! files the same commit changed (`-C`, unless `set_blame_copies` says not
//! to), and honors `.git-blame-ignore-revs` and `blame.ignoreRevsFile`.
//! libgit2, the fallback, skips whitespace but can do none of the rest.
//! Both blame the file as committed at `HEAD`.
//!
//! Many files are blamed at once: `git blame` runs for several of them at a
//! time (`parallel::each`), and libgit2, which is not shared between threads,
//! takes one by one those it failed for.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Once, OnceLock};

use git2::BlameOptions;

use super::{BlameHunkInfo, BlameInfo, GitRepo, identity, name_and_email};

/// The file `git blame` reads revisions to ignore from, by convention.
const IGNORE_REVS_FILE: &str = ".git-blame-ignore-revs";

/// Said once, when `git blame` rejects the revisions to ignore.
static IGNORE_REVS_REJECTED: Once = Once::new();

/// Whether blame follows the lines copied between files (`set_blame_copies`).
static COPIES: OnceLock<bool> = OnceLock::new();

/// Set, for the command about to run, whether `git blame` follows the
/// lines moved or copied from the other files a commit changed (`-C`). It
/// does unless told not to: following them is most of the time of a blame,
/// and without it whoever moved the lines is their author.
pub fn set_blame_copies(follow: bool) {
    let _ = COPIES.set(follow);
}

/// The lines of each author, and when the newest of them was written,
/// ordered as [`GitRepo::blame_file`] says.
fn per_author(hunks: impl Iterator<Item = Hunk>) -> Vec<BlameInfo> {
    let mut map: HashMap<String, BlameInfo> = HashMap::new();
    for hunk in hunks {
        let info = map
            .entry(identity(&hunk.author, &hunk.email))
            .or_insert_with(|| BlameInfo {
                author: hunk.author.clone(),
                email: hunk.email.clone(),
                lines: 0,
                last_commit_time: hunk.time,
            });
        info.lines += hunk.lines;
        info.last_commit_time = info.last_commit_time.max(hunk.time);
    }
    let mut authors: Vec<(String, BlameInfo)> = map.into_iter().collect();
    authors.sort_by_key(owner_rank);
    authors.into_iter().map(|(_, info)| info).collect()
}

/// Most lines first, then the most recent, then the identity.
fn owner_rank((identity, info): &(String, BlameInfo)) -> (Reverse<usize>, Reverse<i64>, String) {
    (
        Reverse(info.lines),
        Reverse(info.last_commit_time),
        identity.clone(),
    )
}

/// A run of lines last changed by one author at one time.
#[derive(Debug, PartialEq)]
struct Hunk {
    author: String,
    email: String,
    /// When the lines were written (author date).
    time: i64,
    /// When they were committed.
    committed: i64,
    /// First line of the run (1-based).
    start_line: usize,
    lines: usize,
}

impl GitRepo {
    /// Run git blame on a file and return per-author contributions.
    /// `rel_path` is relative to the git root.
    ///
    /// Authors come by lines, most first; a tie goes to the author of the
    /// most recent of those lines, then to the identity first in
    /// alphabetical order, so the first one is the file's owner on every run.
    #[cfg(test)]
    pub fn blame_file(&self, rel_path: &Path) -> Result<Vec<BlameInfo>, Box<dyn Error>> {
        self.blame_file_since(rel_path, None)
    }

    /// Like [`Self::blame_file`], counting only the lines committed since
    /// `since`, by commit date as the history walks read it.
    #[cfg(test)]
    pub fn blame_file_since(
        &self,
        rel_path: &Path,
        since: Option<i64>,
    ) -> Result<Vec<BlameInfo>, Box<dyn Error>> {
        self.blame_files_since(&[rel_path.to_path_buf()], since)
            .remove(0)
    }

    /// The per-author contributions of each of `paths`, relative to the git
    /// root, in their order and ordered as [`Self::blame_file`] says. With
    /// `since`, only the lines committed since it count, by commit date as
    /// the history walks read it.
    pub fn blame_files_since(
        &self,
        paths: &[PathBuf],
        since: Option<i64>,
    ) -> Vec<Result<Vec<BlameInfo>, Box<dyn Error>>> {
        let recent = |h: &Hunk| since.is_none_or(|ts| h.committed >= ts);
        self.hunks_of(paths)
            .into_iter()
            .map(|hunks| Ok(per_author(hunks?.into_iter().filter(recent))))
            .collect()
    }

    /// [`Self::blame_files_since`], with a warning for each file that
    /// cannot be blamed, which gives `None`.
    pub fn blame_files_or_warn(
        &self,
        paths: &[PathBuf],
        since: Option<i64>,
    ) -> Vec<Option<Vec<BlameInfo>>> {
        let warn = |path: &Path, e| eprintln!("warning: blame {}: {e}", path.display());
        let blamed = self.blame_files_since(paths, since).into_iter();
        paths
            .iter()
            .zip(blamed)
            .map(|(path, blames)| blames.map_err(|e| warn(path, e)).ok())
            .collect()
    }

    /// The blame of each of `paths` per hunk, preserving line ranges.
    /// Used to join blame attribution with per-line FSM classification.
    pub fn blame_hunks_of(
        &self,
        paths: &[PathBuf],
    ) -> Vec<Result<Vec<BlameHunkInfo>, Box<dyn Error>>> {
        let info = |h: Hunk| BlameHunkInfo {
            author: h.author,
            email: h.email,
            start_line: h.start_line,
            lines: h.lines,
        };
        self.hunks_of(paths)
            .into_iter()
            .map(|hunks| Ok(hunks?.into_iter().map(info).collect()))
            .collect()
    }

    /// The blame of each of `paths`, in their order, through `git blame`,
    /// several files at a time, or, failing that, libgit2.
    fn hunks_of(&self, paths: &[PathBuf]) -> Vec<Result<Vec<Hunk>, Box<dyn Error>>> {
        if paths.is_empty() {
            return Vec::new();
        }
        self.warn_if_shallow();
        let root = self.root.as_path();
        let copies = *COPIES.get().unwrap_or(&true);
        let blamed = crate::parallel::each(paths, |path| blame_with(root, "git", path, copies));
        paths
            .iter()
            .zip(blamed)
            .map(|(path, hunks)| match hunks {
                Some(hunks) => Ok(hunks),
                None => self.blame_with_libgit2(path),
            })
            .collect()
    }

    /// The blame of a file through libgit2, with authors read through
    /// `.mailmap` and changes of whitespace skipped.
    fn blame_with_libgit2(&self, rel_path: &Path) -> Result<Vec<Hunk>, Box<dyn Error>> {
        let mut opts = BlameOptions::new();
        opts.use_mailmap(true).ignore_whitespace(true);
        let blame = self.repo.blame_file(rel_path, Some(&mut opts))?;
        Ok(blame
            .iter()
            .map(|hunk| {
                let sig = hunk.final_signature();
                let (author, email) = name_and_email(sig.as_ref());
                let time = sig.map_or(0, |s| s.when().seconds());
                Hunk {
                    author,
                    email,
                    time,
                    committed: hunk.final_committer().map_or(time, |s| s.when().seconds()),
                    start_line: hunk.final_start_line(),
                    lines: hunk.lines_in_hunk(),
                }
            })
            .collect())
    }
}

/// The blame of a file of the repository at `root` through `program`
/// (`git`); `None` when it cannot run or fails, such as when the program is
/// missing. When it fails only with the revisions to ignore, which
/// `git blame` rejects whole for one bad line, it runs again without them,
/// and says so once. With `copies` it follows the lines copied between
/// files.
fn blame_with(root: &Path, program: &str, rel_path: &Path, copies: bool) -> Option<Vec<Hunk>> {
    let ignore_revs = root.join(IGNORE_REVS_FILE).is_file();
    let run = |ignore_revs| {
        let flags = Flags {
            ignore_revs,
            copies,
        };
        run_blame(root, program, rel_path, flags)
    };
    if let Some(hunks) = run(ignore_revs) {
        return Some(hunks);
    }
    if !ignore_revs {
        return None;
    }
    let hunks = run(false)?;
    IGNORE_REVS_REJECTED.call_once(|| {
        eprintln!("warning: git blame cannot read {IGNORE_REVS_FILE}; blaming without it")
    });
    Some(hunks)
}

/// What a run of `git blame` is asked for besides `-w -M`.
#[derive(Clone, Copy)]
struct Flags {
    /// Skip the revisions of `.git-blame-ignore-revs`.
    ignore_revs: bool,
    /// Follow the lines copied from the files a commit changed (`-C`).
    copies: bool,
}

/// One run of `program blame`.
fn run_blame(root: &Path, program: &str, rel_path: &Path, flags: Flags) -> Option<Vec<Hunk>> {
    let mut command = Command::new(program);
    command
        .arg("-C")
        .arg(root)
        .args(["blame", "--line-porcelain", "-w", "-M"]);
    if flags.copies {
        command.arg("-C");
    }
    if flags.ignore_revs {
        command.args(["--ignore-revs-file", IGNORE_REVS_FILE]);
    }
    command.arg("HEAD").arg("--").arg(rel_path);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| parse_porcelain(&String::from_utf8_lossy(&output.stdout)))
}

/// The runs of lines of `git blame --line-porcelain`. Each line comes
/// after a header (`<sha> <orig> <final> [<count>]`) and the fields of its
/// commit (`author`, `author-mail`, `author-time`), and starts with a tab.
fn parse_porcelain(text: &str) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut line = Hunk {
        author: String::new(),
        email: String::new(),
        time: 0,
        committed: 0,
        start_line: 0,
        lines: 1,
    };
    for row in text.lines() {
        match row.starts_with('\t') {
            true => push_line(&mut hunks, &line),
            false => line.read(row),
        }
    }
    hunks
}

impl Hunk {
    /// Take what a row of the porcelain, other than a line of the file, says.
    fn read(&mut self, row: &str) {
        let (key, value) = row.split_once(' ').unwrap_or((row, ""));
        let time = || value.trim().parse().unwrap_or(0);
        match key {
            "author" => self.author = value.to_string(),
            "author-mail" => {
                self.email = value
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string()
            }
            "author-time" => self.time = time(),
            "committer-time" => self.committed = time(),
            _ => self.start_line = final_line(row).unwrap_or(self.start_line),
        }
    }
}

/// The final line number of a header row: its first word is a commit id.
fn final_line(row: &str) -> Option<usize> {
    let mut words = row.split(' ');
    let id = words.next()?;
    if id.len() < 40 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    words.nth(1)?.parse().ok()
}

/// Add one line to the runs, joining it to the last one when it follows it
/// and has the same author and time.
fn push_line(hunks: &mut Vec<Hunk>, line: &Hunk) {
    if let Some(last) = hunks.last_mut()
        && last.author == line.author
        && last.email == line.email
        && last.time == line.time
        && last.committed == line.committed
        && last.start_line + last.lines == line.start_line
    {
        last.lines += 1;
        return;
    }
    hunks.push(Hunk {
        author: line.author.clone(),
        email: line.email.clone(),
        ..*line
    });
}

#[cfg(test)]
#[path = "blame_test.rs"]
mod tests;
