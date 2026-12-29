//! What each coding agent reads: the names of its files, which of them wins
//! in a directory and how many bytes fit. Built-in defaults that
//! `[docs.agents]` in `.kimun.toml` changes or extends.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use crate::config::{AgentConfig, Select};

/// The agent whose `@` mentions are imports.
pub const CLAUDE: &str = "claude";

/// How an agent picks and reads its files.
#[derive(Debug, PartialEq)]
pub struct Agent {
    pub name: String,
    /// Names, or paths such as `.claude/CLAUDE.md`, under each directory.
    files: Vec<PathBuf>,
    pub select: Select,
    /// Bytes shared by the files of a load, from the root down.
    pub max_bytes: Option<usize>,
}

impl Agent {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            files: Vec::new(),
            select: Select::All,
            max_bytes: None,
        }
    }

    fn reading(mut self, files: &[&str]) -> Self {
        self.files = files.iter().map(PathBuf::from).collect();
        self
    }

    /// Each key given replaces that key alone.
    fn configure(&mut self, config: &AgentConfig) {
        if let Some(files) = &config.files {
            self.files = files.iter().filter_map(|name| plain(name)).collect();
        }
        if let Some(select) = config.select {
            self.select = select;
        }
        self.max_bytes = config.max_bytes.or(self.max_bytes);
    }

    /// The directory `path` counts for and its place among the files of the
    /// agent; none when the agent does not read it. The longest name wins:
    /// `.claude/CLAUDE.md` counts for the directory that holds `.claude`.
    pub fn place<'p>(&self, path: &'p Path) -> Option<(&'p Path, usize)> {
        let (rank, name) = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, name)| path.ends_with(name))
            .max_by_key(|(_, name)| name.components().count())?;
        let dir = path.ancestors().nth(name.components().count())?;
        Some((dir, rank))
    }
}

/// A name as compared, without `./`; none for one that names no file under
/// a directory.
fn plain(name: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => (),
            _ => return None,
        }
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

/// The agents known, by name.
pub struct Agents(BTreeMap<String, Agent>);

impl Agents {
    /// The built-in agents, changed and extended by `config`.
    pub fn new(config: &BTreeMap<String, AgentConfig>) -> Self {
        let mut agents: BTreeMap<String, Agent> = built_in()
            .into_iter()
            .map(|agent| (agent.name.clone(), agent))
            .collect();
        for (name, config) in config {
            agents
                .entry(name.clone())
                .or_insert_with(|| Agent::new(name))
                .configure(config);
        }
        Self(agents)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Agent> {
        self.0.values()
    }

    /// Whether some agent reads `path` as instructions.
    pub fn read(&self, path: &Path) -> bool {
        self.iter().any(|agent| agent.place(path).is_some())
    }

    /// Whether some agent working in `dir` reads `path`.
    pub fn read_from(&self, dir: &Path, path: &Path) -> bool {
        self.iter()
            .filter_map(|agent| agent.place(path))
            .any(|(holds, _)| dir.starts_with(holds))
    }
}

/// `agents` is the family of tools that read `AGENTS.md`, with the
/// precedence and the budget of Codex.
fn built_in() -> [Agent; 3] {
    let agents = Agent {
        select: Select::First,
        max_bytes: Some(32 * 1024),
        ..Agent::new("agents")
    };
    [
        agents.reading(&["AGENTS.override.md", "AGENTS.md"]),
        Agent::new(CLAUDE).reading(&["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"]),
        Agent::new("gemini").reading(&["GEMINI.md"]),
    ]
}

#[cfg(test)]
#[path = "agents_test.rs"]
mod tests;
