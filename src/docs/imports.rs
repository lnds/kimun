//! Estimate local Claude imports from the filtered walk. Never open a path supplied by prose.
use super::{context, markdown};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

const MAX_DEPTH: usize = 4;
const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Default, Debug, PartialEq, Serialize)]
pub(super) struct Expansion {
    pub imported_tokens: usize,
    pub imported_files: BTreeSet<PathBuf>,
    pub import_warnings: BTreeSet<Warning>,
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub(super) struct Warning {
    pub file: PathBuf,
    pub line: usize,
    pub reason: &'static str,
}

struct Page {
    tokens: usize,
    links: Vec<(usize, String)>,
}

impl Page {
    fn new(text: &str) -> Self {
        let links = if text.contains('@') {
            markdown::scan(text).imports
        } else {
            Vec::new()
        };
        Self {
            tokens: context::tokens(text),
            links,
        }
    }
}

#[derive(Default)]
pub(super) struct Catalog {
    regular: HashSet<PathBuf>,
    pages: HashMap<PathBuf, Option<Page>>,
}

impl Catalog {
    pub fn include(&mut self, path: &Path) {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            self.regular.insert(path.to_owned());
        }
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.regular.contains(path)
    }

    pub fn instruction(&mut self, path: &Path, text: &str) {
        self.pages.insert(path.to_owned(), Some(Page::new(text)));
    }

    fn page(&mut self, root: &Path, path: &Path) -> Option<&Page> {
        let key = self.regular.get(path)?;
        self.pages
            .entry(key.clone())
            .or_insert_with(|| {
                let full = root.join(key);
                let info = full.symlink_metadata().ok()?;
                if !info.is_file() || info.len() > MAX_BYTES || full.canonicalize().ok()? != full {
                    return None;
                }
                let text = std::fs::read_to_string(full).ok()?;
                Some(Page::new(&text))
            })
            .as_ref()
    }

    pub fn expand(&mut self, root: &Path, direct: Vec<PathBuf>) -> Expansion {
        let mut walk = Traversal::default();
        for file in &direct {
            walk.visit(self, root, file);
        }
        // A shorter route can expand the same source later in this traversal.
        for (target, warning) in walk.limited {
            if !walk.depths.contains_key(&target) {
                walk.warnings.insert(warning);
            }
        }
        for file in direct {
            walk.imported.remove(&file);
        }
        Expansion {
            imported_tokens: walk.imported.values().sum(),
            imported_files: walk.imported.into_keys().collect(),
            import_warnings: walk.warnings,
        }
    }
}

fn target(file: &Path, name: &str) -> Option<PathBuf> {
    if name.starts_with('~') || name.contains([':', '\\']) {
        return None;
    }
    Path::new(name)
        .components()
        .try_fold(file.parent()?.to_owned(), resolve)
}

fn resolve(mut path: PathBuf, component: Component<'_>) -> Option<PathBuf> {
    match component {
        Component::Normal(part) => path.push(part),
        Component::CurDir => (),
        Component::ParentDir if path.pop() => (),
        _ => return None,
    }
    Some(path)
}

#[derive(Default)]
struct Traversal {
    stack: Vec<PathBuf>,
    depths: HashMap<PathBuf, usize>,
    imported: BTreeMap<PathBuf, usize>,
    warnings: BTreeSet<Warning>,
    limited: Vec<(PathBuf, Warning)>,
}

impl Traversal {
    fn visit(&mut self, catalog: &mut Catalog, root: &Path, file: &Path) {
        let depth = self.stack.len();
        if self.depths.get(file).is_some_and(|&seen| seen <= depth) {
            return;
        }
        let Some(page) = catalog.page(root, file) else {
            return;
        };
        self.depths.insert(file.to_owned(), depth);
        self.imported.insert(file.to_owned(), page.tokens);
        self.stack.push(file.to_owned());
        for (line, name) in page.links.clone() {
            if let Err(reason) = self.follow(catalog, root, file, line, &name) {
                self.warnings.insert(Warning {
                    file: file.to_owned(),
                    line,
                    reason,
                });
            }
        }
        self.stack.pop();
    }

    fn follow(
        &mut self,
        catalog: &mut Catalog,
        root: &Path,
        file: &Path,
        line: usize,
        name: &str,
    ) -> Result<(), &'static str> {
        let path = target(file, name).ok_or("outside-root")?;
        if self.stack.contains(&path) {
            return Err("cycle");
        }
        if self.stack.len() > MAX_DEPTH {
            self.limited.push((
                path,
                Warning {
                    file: file.to_owned(),
                    line,
                    reason: "depth-limit",
                },
            ));
            return Ok(());
        }
        if catalog.page(root, &path).is_none() {
            return Err("missing-or-excluded");
        }
        self.visit(catalog, root, &path);
        Ok(())
    }
}

#[cfg(test)]
#[path = "imports_test.rs"]
mod tests;
