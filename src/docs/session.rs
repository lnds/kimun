//! Project instructions selected from the analysis root to a session's initial directory.
//! This is a simulation. It neither reads a client profile nor invokes an agent.
use crate::walk::{self, WalkConfig};
use serde::Serialize;
use std::{
    collections::HashSet,
    error::Error,
    fs, io,
    path::{Component, Path, PathBuf},
};

mod codex;
mod report;

#[derive(Clone, Copy, clap::ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Codex,
}

#[derive(clap::Args, Default)]
pub struct Options {
    /// Simulate project instructions for one client instead of listing all loads
    #[arg(long, conflicts_with = "max_tokens")]
    agent: Option<Agent>,
    /// Session start directory, relative to the analysis root (default: .)
    #[arg(long, requires = "agent", value_name = "DIR")]
    from: Option<PathBuf>,
    /// Combined project instruction budget in bytes (Codex default: 32768)
    #[arg(long, requires = "agent", value_name = "N")]
    max_bytes: Option<usize>,
}

#[derive(Serialize)]
struct Session {
    schema_version: u8,
    agent: Agent,
    directory: PathBuf,
    max_bytes: usize,
    loaded_bytes: usize,
    estimated_tokens: usize,
    excluded: usize,
    files: Vec<Guide>,
}

#[derive(Serialize)]
struct Guide {
    path: PathBuf,
    status: &'static str,
    loaded_bytes: usize,
    estimated_tokens: usize,
}

impl Guide {
    fn skipped(path: PathBuf, status: &'static str) -> Self {
        Self {
            path,
            status,
            loaded_bytes: 0,
            estimated_tokens: 0,
        }
    }
}

struct Inventory {
    root: PathBuf,
    files: HashSet<PathBuf>,
}

fn relative(start: &Path) -> Result<PathBuf, &'static str> {
    let mut directory = PathBuf::new();
    for part in start.components() {
        match part {
            Component::CurDir => (),
            Component::Normal(name) => directory.push(name),
            _ => return Err("--from must be under the analysis root, without '..'"),
        }
    }
    Ok(directory)
}

fn inventory(cfg: &WalkConfig<'_>, start: &Path) -> Result<Inventory, Box<dyn Error>> {
    let root = cfg.path.canonicalize()?;
    let mut reached = false;
    let mut files = HashSet::new();
    let target = root.join(start);
    let entries = walk::walk_where(&root, cfg.exclude_tests(), cfg.filter, move |entry| {
        target.starts_with(entry.path())
            || (entry.file_type().is_some_and(|ft| ft.is_file())
                && codex::is_guide(entry.file_name()))
    });
    for entry in entries {
        let entry = entry?;
        let path = entry.path().strip_prefix(&root)?;
        let Some(kind) = entry.file_type() else {
            continue;
        };
        reached |= kind.is_dir() && path == start;
        if kind.is_file() {
            files.insert(path.to_owned());
        }
    }
    if !reached {
        return Err("--from must be an existing directory in the filtered walk".into());
    }
    Ok(Inventory { root, files })
}

impl Inventory {
    // An excluded override must not silently promote its lower-priority sibling.
    fn candidate(&self, path: PathBuf) -> io::Result<Option<PathBuf>> {
        let full = self.root.join(&path);
        match fs::symlink_metadata(&full) {
            Ok(info) if info.is_symlink() => Ok(Some(path)),
            Ok(info) if info.is_file() => {
                // Ask the filesystem how the accepted name was stored, so
                // filters still apply to that spelling on case-insensitive volumes.
                let real = full.canonicalize()?;
                let local = real.strip_prefix(&self.root).unwrap_or(&path);
                Ok(Some(local.to_path_buf()))
            }
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

fn simulate(
    cfg: &WalkConfig<'_>,
    agent: Agent,
    options: Options,
) -> Result<Session, Box<dyn Error>> {
    let start = relative(options.from.as_deref().unwrap_or(Path::new(".")))?;
    let inventory = inventory(cfg, &start)?;
    let chain: Vec<_> = start.ancestors().collect();
    let mut session = Session {
        schema_version: 1,
        agent,
        directory: if start.as_os_str().is_empty() {
            ".".into()
        } else {
            start.clone()
        },
        max_bytes: options.max_bytes.unwrap_or(codex::DEFAULT_BYTES),
        loaded_bytes: 0,
        estimated_tokens: 0,
        excluded: 0,
        files: Vec::new(),
    };
    for dir in chain.into_iter().rev() {
        match agent {
            Agent::Codex => codex::add_layer(&mut session, &inventory, dir)?,
        }
    }
    session.excluded = session
        .files
        .iter()
        .filter(|g| g.status == "excluded")
        .count();
    Ok(session)
}

pub(super) fn run(
    cfg: &WalkConfig<'_>,
    output: crate::options::OutputMode,
    top: Option<usize>,
    max_tokens: Option<usize>,
    options: Options,
) -> Result<(), Box<dyn Error>> {
    let Some(agent) = options.agent else {
        return super::context_report::run(cfg, output, top, max_tokens);
    };
    report::print(&simulate(cfg, agent, options)?, output, top)
}

#[cfg(test)]
#[path = "session_test.rs"]
mod tests;
