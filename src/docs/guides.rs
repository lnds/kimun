//! The files of instructions that count in the loads of an analysed
//! directory: those above it are read from a walk of its repository.

use std::error::Error;
use std::path::{Path, PathBuf};

use super::agents::Agents;
use super::context::{Role, tokens};
use super::imports::Catalog;
use super::loads::{Guide, Page};
use crate::walk::{WalkConfig, is_non_production_dir};

/// The analysed directory in its repository.
pub struct Place {
    pub root: PathBuf,
    pub base: PathBuf,
    /// `base` relative to `root`.
    pub prefix: PathBuf,
}

impl Place {
    pub fn of(path: &Path) -> Result<Self, Box<dyn Error>> {
        let base = path.canonicalize()?;
        let discovered = super::repository_root(path)?;
        let root = match base.starts_with(&discovered) {
            true => discovered,
            false => base.clone(),
        };
        let prefix = base.strip_prefix(&root)?.to_path_buf();
        Ok(Self { root, base, prefix })
    }

    /// A path of the repository as seen from the analysed directory.
    fn seen_from_base(&self, path: &Path) -> PathBuf {
        let up: PathBuf = self.prefix.iter().map(|_| "..").collect();
        up.join(path)
    }
}

/// A context file that could not be read.
#[derive(serde::Serialize)]
pub struct Unmeasured {
    pub path: PathBuf,
    pub role: Role,
    pub reason: &'static str,
}

pub fn is_file_or_link(path: &Path) -> bool {
    path.is_symlink() || path.is_file()
}

/// Read the rest of the repository around an analysed subdirectory: its
/// regular files go to `catalog`, so Claude imports like `@../../AGENTS.md`
/// resolve, and the instructions read from above it are returned, relative
/// to the root.
/// Entries under `base` are already filtered relative to `cfg.path`; entries
/// outside `base` are filtered relative to `root`. An analysed directory of
/// tests is read with the tests around it.
fn include_repository(
    cfg: &WalkConfig<'_>,
    place: &Place,
    agents: &Agents,
    catalog: &mut Catalog,
) -> Vec<PathBuf> {
    let in_tests = place
        .prefix
        .iter()
        .filter_map(|name| name.to_str())
        .any(is_non_production_dir);
    let mut above = Vec::new();
    for entry in crate::walk::walk(&place.root, cfg.exclude_tests() && !in_tests, cfg.filter) {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Ok(relative) = path.strip_prefix(&place.root) else {
            continue;
        };
        if path.starts_with(&place.base) {
            continue;
        }
        if entry.file_type().is_some_and(|ft| ft.is_file()) {
            catalog.include(relative);
        }
        if agents.read_from(&place.prefix, relative) && is_file_or_link(path) {
            above.push(relative.to_owned());
        }
    }
    above
}

/// The file `path` leads to, relative to `root`, and its text.
pub fn read_context(path: &Path, root: &Path) -> Result<(PathBuf, String), &'static str> {
    let full = path.canonicalize().map_err(|_| "unreadable")?;
    let source = full.strip_prefix(root).map_err(|_| "outside-root")?;
    let text = std::fs::read_to_string(&full).map_err(|_| "unreadable")?;
    Ok((source.to_owned(), text))
}

/// The instructions above the analysed directory, read into `catalog`; the
/// ones that cannot be read go to `unmeasured`.
pub(super) fn guides_above(
    cfg: &WalkConfig<'_>,
    place: &Place,
    agents: &Agents,
    catalog: &mut Catalog,
    unmeasured: &mut Vec<Unmeasured>,
) -> Vec<Guide> {
    if place.base == place.root {
        return Vec::new();
    }
    include_repository(cfg, place, agents, catalog)
        .into_iter()
        .map(|path| {
            let walked = place.root.join(&path);
            let page = match read_context(&walked, &place.root) {
                Ok((source, text)) => Some(page(catalog, source, text)),
                Err(reason) => {
                    unmeasured.push(Unmeasured {
                        path: place.seen_from_base(&path),
                        role: Role::Instructions,
                        reason,
                    });
                    None
                }
            };
            Guide { path, walked, page }
        })
        .collect()
}

pub(super) fn page(catalog: &mut Catalog, source: PathBuf, text: String) -> Page {
    catalog.instruction(&source, &text);
    Page {
        tokens: tokens(&text),
        source,
        text,
    }
}
