//! Inventory the walk once. Imports can only refer to regular files the walk kept.
use super::{
    context::{Load, Repeated, Role},
    imports::Catalog,
};
use crate::{git::GitRepo, walk::WalkConfig};
use std::{
    collections::HashSet,
    error::Error,
    path::{Path, PathBuf},
};

/// A context file and what is measured of it.
pub struct ContextFile {
    /// As walked, for display.
    pub path: PathBuf,
    pub role: Role,
    pub tokens: usize,
    pub rules: usize,
    pub dead: usize,
    /// Commits and last change, in a git repository.
    pub commits: Option<usize>,
    pub changed: Option<i64>,
}

#[derive(serde::Serialize)]
pub struct Unmeasured {
    pub path: PathBuf,
    pub role: Role,
    pub reason: &'static str,
}

pub struct ContextReport {
    pub unmeasured: Vec<Unmeasured>,
    pub files: Vec<ContextFile>,
    pub loads: Vec<Load>,
    pub repeated: Vec<Repeated>,
}

fn inventory(cfg: &WalkConfig<'_>, prefix: &Path, catalog: &mut Catalog) -> Vec<(PathBuf, Role)> {
    crate::walk::walk(cfg.path, cfg.exclude_tests(), cfg.filter)
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let relative = path.strip_prefix(cfg.path).ok()?;
            if entry.file_type()?.is_file() {
                catalog.include(&prefix.join(relative));
            }
            let role = super::context::role(relative)?;
            (path.is_symlink() || path.is_file()).then(|| (path.to_owned(), role))
        })
        .collect()
}

/// Add regular files from the rest of the repository outside `base` so Claude
/// imports like `@../../AGENTS.md` resolve from a subdirectory analysis.
/// Entries under `base` are already filtered relative to `cfg.path`; entries
/// outside `base` are filtered relative to `root`.
fn include_repository(cfg: &WalkConfig<'_>, root: &Path, base: &Path, catalog: &mut Catalog) {
    for entry in crate::walk::walk(root, cfg.exclude_tests(), cfg.filter).flatten() {
        let path = entry.path();
        if path.starts_with(base) {
            continue;
        }
        if entry.file_type().is_some_and(|ft| ft.is_file())
            && let Ok(relative) = path.strip_prefix(root)
        {
            catalog.include(relative);
        }
    }
}

fn read_context(path: &Path, root: &Path) -> Result<(PathBuf, String), &'static str> {
    let full = path.canonicalize().map_err(|_| "unreadable")?;
    full.strip_prefix(root).map_err(|_| "outside-root")?;
    let text = std::fs::read_to_string(&full).map_err(|_| "unreadable")?;
    Ok((full, text))
}

pub(super) fn collect(cfg: &WalkConfig<'_>) -> Result<ContextReport, Box<dyn Error>> {
    let base = cfg.path.canonicalize()?;
    let discovered = super::repository_root(cfg.path)?;
    let root = if base.starts_with(&discovered) {
        discovered
    } else {
        base.clone()
    };
    let prefix = base.strip_prefix(&root).unwrap_or(Path::new(""));
    let repository = super::repository(&root);
    let history = GitRepo::open(&root)
        .ok()
        .and_then(|git| git.commits_by_file().ok());
    let mut catalog = Catalog::default();
    let mut files = Vec::new();
    let mut unmeasured = Vec::new();
    let mut texts = Vec::new();
    let mut roles = Vec::new();
    let mut sources = Vec::new();
    let mut read = HashSet::new();
    let mut unique = Vec::new();
    for (path, role) in inventory(cfg, prefix, &mut catalog) {
        let relative = path.strip_prefix(cfg.path)?;
        let (full, text) = match read_context(&path, &root) {
            Ok(read) => read,
            Err(reason) => {
                unmeasured.push(Unmeasured {
                    path: relative.to_owned(),
                    role,
                    reason,
                });
                continue;
            }
        };
        // A link to a file already read, such as AGENTS.md to CLAUDE.md,
        // repeats nothing.
        if read.insert(full.clone()) {
            unique.push(files.len());
        }
        let tokens = super::context::tokens(&text);
        let source = full.strip_prefix(&root)?;
        sources.push(source.to_owned());
        if role == Role::Instructions {
            catalog.instruction(source, &text);
        }
        let commits = history.as_ref().map(|h| h.get(source));
        files.push(ContextFile {
            path: path.clone(),
            role,
            tokens,
            rules: super::context::rules(&text),
            dead: super::refs::check(&full, &text, &repository).dead.len(),
            commits: commits.map(|c| c.map_or(0, Vec::len)),
            changed: commits.flatten().and_then(|c| c.iter().map(|c| c.1).max()),
        });
        roles.push((relative.to_path_buf(), role, tokens));
        texts.push(text);
    }
    let loads = expanded_loads(cfg, &mut catalog, &root, &base, &roles, &sources);
    Ok(ContextReport {
        unmeasured,
        loads,
        repeated: repeated(&texts, &unique),
        files,
    })
}

fn expanded_loads(
    cfg: &WalkConfig<'_>,
    catalog: &mut Catalog,
    root: &Path,
    base: &Path,
    roles: &[(PathBuf, Role, usize)],
    sources: &[PathBuf],
) -> Vec<Load> {
    let mut loads = super::context::loads(roles);
    if base != root && loads.iter().any(|load| load.family == "claude") {
        include_repository(cfg, root, base, catalog);
    }
    for load in loads.iter_mut().filter(|load| load.family == "claude") {
        let direct = load.files.iter().map(|&i| sources[i].clone()).collect();
        load.expansion = catalog.expand(root, direct);
    }
    loads
}

fn repeated(texts: &[String], unique: &[usize]) -> Vec<Repeated> {
    let pages = unique
        .iter()
        .map(|&i| texts[i].as_str())
        .collect::<Vec<_>>();
    let mut found = super::context::repeated(&pages);
    for line in &mut found {
        for (index, _) in &mut line.places {
            *index = unique[*index];
        }
    }
    found
}
