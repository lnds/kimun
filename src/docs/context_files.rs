//! Inventory the walk once. Imports can only refer to regular files the walk kept.
use super::{
    agents::Agents,
    context::{Repeated, Role},
    guides::{Place, Unmeasured, guides_above, is_file_or_link, page, read_context},
    imports::Catalog,
    loads::{Guide, Load},
};
use crate::{config::KimunConfig, git::GitRepo, walk::WalkConfig};
use std::{collections::HashSet, error::Error, path::PathBuf};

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

pub struct ContextReport {
    pub unmeasured: Vec<Unmeasured>,
    pub files: Vec<ContextFile>,
    /// The instructions the loads name, above the analysed directory too.
    pub guides: Vec<Guide>,
    pub loads: Vec<Load>,
    pub repeated: Vec<Repeated>,
}

fn inventory(
    cfg: &WalkConfig<'_>,
    place: &Place,
    agents: &Agents,
    catalog: &mut Catalog,
) -> Vec<(PathBuf, Role)> {
    crate::walk::walk(cfg.path, cfg.exclude_tests(), cfg.filter)
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let relative = path.strip_prefix(cfg.path).ok()?;
            let in_root = place.prefix.join(relative);
            if entry.file_type()?.is_file() {
                catalog.include(&in_root);
            }
            let role = match agents.read(&in_root) {
                true => Role::Instructions,
                false => super::context::role(relative)?,
            };
            is_file_or_link(path).then(|| (path.to_owned(), role))
        })
        .collect()
}

pub(super) fn collect(cfg: &WalkConfig<'_>) -> Result<ContextReport, Box<dyn Error>> {
    let place = Place::of(cfg.path)?;
    let agents = Agents::new(&KimunConfig::load_from(&place.root).docs.agents);
    let repository = super::repository(&place.root);
    let history = GitRepo::open(&place.root)
        .ok()
        .and_then(|git| git.commits_by_file().ok());
    let mut catalog = Catalog::default();
    let mut files = Vec::new();
    let mut unmeasured = Vec::new();
    let mut texts = Vec::new();
    let mut guides = Vec::new();
    let mut read = HashSet::new();
    let mut unique = Vec::new();
    for (path, role) in inventory(cfg, &place, &agents, &mut catalog) {
        let relative = path.strip_prefix(cfg.path)?;
        let guide = |page| Guide {
            path: place.prefix.join(relative),
            walked: path.clone(),
            page,
        };
        let (source, text) = match read_context(&path, &place.root) {
            Ok(read) => read,
            Err(reason) => {
                if role == Role::Instructions {
                    guides.push(guide(None));
                }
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
        if read.insert(source.clone()) {
            unique.push(files.len());
        }
        let commits = history.as_ref().map(|h| h.get(&source));
        let full = place.root.join(&source);
        files.push(ContextFile {
            path: path.clone(),
            role,
            tokens: super::context::tokens(&text),
            rules: super::context::rules(&text),
            dead: super::refs::check(&full, &text, &repository).dead.len(),
            commits: commits.map(|c| c.map_or(0, Vec::len)),
            changed: commits.flatten().and_then(|c| c.iter().map(|c| c.1).max()),
        });
        if role == Role::Instructions {
            guides.push(guide(Some(page(&mut catalog, source, text.clone()))));
        }
        texts.push(text);
    }
    guides.extend(guides_above(
        cfg,
        &place,
        &agents,
        &mut catalog,
        &mut unmeasured,
    ));
    let mut loads = super::loads::loads(&guides, &agents, &place.prefix);
    super::loads::expand(&mut loads, &guides, &mut catalog, &place.root);
    Ok(ContextReport {
        unmeasured,
        loads,
        guides,
        repeated: repeated(&texts, &unique),
        files,
    })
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
