//! What each agent working in a directory loads: its files from the root of
//! the repository down, the ones another wins over, and where its budget of
//! bytes runs out.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::agents::{Agent, Agents, CLAUDE};
use super::context;
use super::imports::{Catalog, Expansion};
use crate::config::Select;
use crate::report_helpers;

/// A file of instructions, of the analysed directory or above it.
pub struct Guide {
    /// Relative to the root of the repository.
    pub path: PathBuf,
    /// As walked, for display.
    pub walked: PathBuf,
    /// None when it could not be read: it still wins over the names after it.
    pub page: Option<Page>,
}

impl Guide {
    pub fn shown(&self) -> String {
        shown(&self.walked)
    }
}

/// A file as reports show it, under its own name though it links to another.
pub fn shown(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match path.parent().map(report_helpers::shown) {
        Some(dir) if !dir.is_empty() && dir != "." => format!("{dir}/{name}"),
        _ => name.into_owned(),
    }
}

pub struct Page {
    /// The file read, relative to the root: the target of a link.
    pub source: PathBuf,
    pub text: String,
    pub tokens: usize,
}

/// Why a file of a load is not read, or not whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Another name of the same directory won.
    Shadowed,
    /// Only its start fits in what was left of the budget.
    Truncated,
    /// The budget had run out before it.
    OverBudget,
}

impl Reason {
    pub fn name(self) -> &'static str {
        match self {
            Reason::Shadowed => "shadowed",
            Reason::Truncated => "truncated",
            Reason::OverBudget => "over-budget",
        }
    }

    /// Whether the budget left it out, rather than another file.
    pub fn is_cut(self) -> bool {
        self != Reason::Shadowed
    }
}

/// A file of a load that is not read, or not whole.
#[derive(Debug, PartialEq)]
pub struct LeftOut {
    /// Index of the guide.
    pub file: usize,
    pub reason: Reason,
    /// None for a file that could not be read.
    pub bytes: Option<usize>,
    pub loaded_bytes: usize,
}

/// What an agent working in a directory reads together.
#[derive(Debug, Default, PartialEq)]
pub struct Load {
    /// Relative to the analysed directory.
    pub dir: PathBuf,
    pub agent: String,
    /// Indexes of the guides that won, from the root down.
    pub files: Vec<usize>,
    /// Of those files whole.
    pub tokens: usize,
    /// Of what fits in the budget of the agent.
    pub loaded_tokens: usize,
    pub left_out: Vec<LeftOut>,
    pub(super) expansion: Expansion,
}

impl Load {
    /// The directory as reports show it.
    pub fn directory(&self) -> String {
        match self.dir.as_os_str().is_empty() {
            true => ".".to_string(),
            false => self.dir.display().to_string(),
        }
    }
}

/// A guide where an agent finds it.
struct Placed<'a> {
    index: usize,
    guide: &'a Guide,
    dir: &'a Path,
    rank: usize,
}

/// The loads of `base` and of every directory under it that holds
/// instructions, for each agent, largest first.
pub fn loads(guides: &[Guide], agents: &Agents, base: &Path) -> Vec<Load> {
    let mut loads: Vec<Load> = agents
        .iter()
        .flat_map(|agent| loads_of(agent, guides, base))
        .collect();
    loads.sort_by(|a, b| {
        b.tokens
            .cmp(&a.tokens)
            .then_with(|| a.dir.cmp(&b.dir))
            .then_with(|| a.agent.cmp(&b.agent))
    });
    loads
}

fn loads_of(agent: &Agent, guides: &[Guide], base: &Path) -> Vec<Load> {
    let mut placed: Vec<Placed> = guides
        .iter()
        .enumerate()
        .filter_map(|(index, guide)| {
            let (dir, rank) = agent.place(&guide.path)?;
            Some(Placed {
                index,
                guide,
                dir,
                rank,
            })
        })
        .collect();
    placed.sort_by_key(|p| (p.dir.components().count(), p.dir, p.rank));
    let mut dirs: BTreeSet<&Path> = placed
        .iter()
        .filter(|p| p.guide.page.is_some() && p.dir.starts_with(base))
        .map(|p| p.dir)
        .collect();
    dirs.insert(base);
    dirs.into_iter()
        .map(|dir| Load {
            dir: dir.strip_prefix(base).unwrap_or(dir).to_path_buf(),
            ..load(agent, placed.iter().filter(|p| dir.starts_with(p.dir)))
        })
        .filter(|load| !load.files.is_empty() || !load.left_out.is_empty())
        .collect()
}

/// The load of the files on the way down to a directory.
fn load<'a>(agent: &Agent, path: impl Iterator<Item = &'a Placed<'a>>) -> Load {
    let mut load = Load {
        agent: agent.name.clone(),
        ..Load::default()
    };
    let mut budget = Budget(agent.max_bytes);
    let mut won = None;
    for Placed {
        index, guide, dir, ..
    } in path
    {
        let shadowed = agent.select == Select::First && won == Some(*dir);
        won = Some(*dir);
        if shadowed {
            load.left_out.push(LeftOut {
                file: *index,
                reason: Reason::Shadowed,
                bytes: guide.page.as_ref().map(|page| page.text.len()),
                loaded_bytes: 0,
            });
            continue;
        }
        let Some(page) = &guide.page else {
            continue;
        };
        load.files.push(*index);
        load.tokens += page.tokens;
        let taken = budget.take(page);
        load.loaded_tokens += taken.tokens;
        if let Some(reason) = taken.cut {
            load.left_out.push(LeftOut {
                file: *index,
                reason,
                bytes: Some(page.text.len()),
                loaded_bytes: taken.bytes,
            });
        }
    }
    load
}

/// Add to the loads of Claude what their files import.
pub(super) fn expand(loads: &mut [Load], guides: &[Guide], catalog: &mut Catalog, root: &Path) {
    for load in loads.iter_mut().filter(|l| l.agent == CLAUDE) {
        let direct = load
            .files
            .iter()
            .filter_map(|&i| Some(guides[i].page.as_ref()?.source.clone()))
            .collect();
        load.expansion = catalog.expand(root, direct);
    }
}

/// The bytes left for the files of a load; none when there is no limit.
struct Budget(Option<usize>);

#[derive(Default)]
struct Taken {
    bytes: usize,
    tokens: usize,
    cut: Option<Reason>,
}

impl Budget {
    /// Take the start of `page` that fits. Blank text spends nothing, as in
    /// Codex, which cuts a file before telling whether it is blank.
    fn take(&mut self, page: &Page) -> Taken {
        let size = page.text.len();
        let Some(left) = &mut self.0 else {
            return Taken {
                bytes: size,
                tokens: page.tokens,
                cut: None,
            };
        };
        if page.text.trim().is_empty() {
            return Taken::default();
        }
        if *left == 0 {
            return Taken {
                cut: Some(Reason::OverBudget),
                ..Taken::default()
            };
        }
        if size <= *left {
            *left -= size;
            return Taken {
                bytes: size,
                tokens: page.tokens,
                cut: None,
            };
        }
        let start = String::from_utf8_lossy(&page.text.as_bytes()[..*left]);
        let cut = Some(Reason::Truncated);
        if start.trim().is_empty() {
            return Taken {
                cut,
                ..Taken::default()
            };
        }
        Taken {
            bytes: std::mem::take(left),
            tokens: context::tokens(&start),
            cut,
        }
    }
}

#[cfg(test)]
#[path = "loads_test.rs"]
mod tests;
