//! Estimate local Claude imports from the filtered walk. Never read a file the walk rejected.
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
    #[serde(skip_serializing)]
    pub unmeasured_imports: BTreeSet<Warning>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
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
    fn new(text: &str, scan_imports: bool) -> Self {
        let links = if scan_imports && text.contains('@') {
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

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

#[derive(Default)]
pub(super) struct Catalog {
    regular: HashSet<PathBuf>,
    pages: HashMap<PathBuf, Option<Page>>,
}

enum Target {
    /// Canonical repo-relative path accepted by the walk (or already loaded as direct).
    Known(PathBuf),
    /// Existing entry inside the repository that could not be measured.
    Unmeasured(&'static str),
    /// No file exists at this path inside the repository.
    Missing,
}

impl Catalog {
    pub fn include(&mut self, path: &Path) {
        self.regular.insert(path.to_owned());
    }

    pub fn instruction(&mut self, path: &Path, text: &str) {
        self.pages
            .insert(path.to_owned(), Some(Page::new(text, true)));
    }

    #[cfg(test)]
    fn seed(&mut self, path: &Path, text: &str) {
        self.regular.insert(path.to_owned());
        self.pages
            .insert(path.to_owned(), Some(Page::new(text, is_markdown(path))));
    }

    fn has_accepted(&self, path: &Path) -> bool {
        self.pages.contains_key(path) || self.regular.contains(path)
    }

    fn classify(&self, root: &Path, path: &Path) -> Target {
        if self.has_accepted(path) {
            return Target::Known(path.to_owned());
        }
        match entry_inside_root(root, path) {
            Entry::Missing => Target::Missing,
            Entry::Symlink => self.classify_symlink(root, path),
            Entry::Regular => classify_regular(root, path),
        }
    }

    fn classify_symlink(&self, root: &Path, path: &Path) -> Target {
        let Ok(real) = root.join(path).canonicalize() else {
            return Target::Unmeasured("missing-or-excluded");
        };
        let Ok(target_rel) = real.strip_prefix(root) else {
            return Target::Unmeasured("outside-root");
        };
        if self.has_accepted(target_rel) {
            Target::Known(target_rel.to_owned())
        } else if real.is_file() {
            Target::Unmeasured("missing-or-excluded")
        } else {
            Target::Missing
        }
    }

    fn page(&mut self, root: &Path, path: &Path) -> Option<&Page> {
        if self.pages.contains_key(path) {
            return self.pages.get(path).and_then(Option::as_ref);
        }
        let key = self.regular.get(path)?.clone();
        let loaded = load_page(root, &key);
        self.pages.entry(key).or_insert(loaded).as_ref()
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
            unmeasured_imports: walk.unmeasured,
        }
    }
}

fn load_page(root: &Path, key: &Path) -> Option<Page> {
    let full = root.join(key);
    let info = full.symlink_metadata().ok()?;
    if !info.is_file() || info.len() > MAX_BYTES || full.canonicalize().ok()? != full {
        return None;
    }
    let text = std::fs::read_to_string(full).ok()?;
    Some(Page::new(&text, is_markdown(key)))
}

/// Confirm exact casing on case-insensitive filesystems so a wrong-case
/// mention behaves the same across macOS and Linux.
fn classify_regular(root: &Path, path: &Path) -> Target {
    let Ok(real) = root.join(path).canonicalize() else {
        return Target::Unmeasured("missing-or-excluded");
    };
    if real.strip_prefix(root).ok() == Some(path) {
        Target::Unmeasured("missing-or-excluded")
    } else {
        Target::Missing
    }
}

enum Entry {
    Regular,
    Symlink,
    Missing,
}

/// Inspect `rel` strictly inside `root` without following any symlink component.
fn entry_inside_root(root: &Path, rel: &Path) -> Entry {
    let Some(parent) = rel.parent() else {
        return Entry::Missing;
    };
    let Some(name) = rel.file_name() else {
        return Entry::Missing;
    };
    let mut cur = root.to_path_buf();
    for part in parent.components() {
        let Component::Normal(dir) = part else {
            return Entry::Missing;
        };
        cur.push(dir);
        let Ok(meta) = cur.symlink_metadata() else {
            return Entry::Missing;
        };
        if meta.is_symlink() {
            return Entry::Symlink;
        }
        if !meta.is_dir() {
            return Entry::Missing;
        }
    }
    let Ok(meta) = cur.join(name).symlink_metadata() else {
        return Entry::Missing;
    };
    if meta.is_symlink() {
        Entry::Symlink
    } else if meta.is_file() {
        Entry::Regular
    } else {
        Entry::Missing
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

/// Whether an unresolved `@` mention looks like an explicit file import rather
/// than prose such as `@types/node`, `@pytest.fixture` or `@/components/Button`.
fn looks_like_import(name: &str) -> bool {
    if name.contains("://") {
        return false;
    }
    if name.starts_with("./")
        || name.starts_with("../")
        || name.starts_with("~/")
        || name.starts_with(".\\")
        || name.starts_with("..\\")
    {
        return true;
    }
    if Path::new(name)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return true;
    }
    if name.contains(':') {
        return false;
    }
    is_markdown(Path::new(name))
}

#[derive(Default)]
struct Traversal {
    stack: Vec<PathBuf>,
    depths: HashMap<PathBuf, usize>,
    imported: BTreeMap<PathBuf, usize>,
    warnings: BTreeSet<Warning>,
    unmeasured: BTreeSet<Warning>,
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
            self.follow(catalog, root, file, line, &name);
        }
        self.stack.pop();
    }

    fn record_warning(&mut self, file: &Path, line: usize, reason: &'static str, unmeasured: bool) {
        let warning = Warning {
            file: file.to_owned(),
            line,
            reason,
        };
        if unmeasured {
            self.unmeasured.insert(warning.clone());
        }
        self.warnings.insert(warning);
    }

    fn record_limited(&mut self, target: PathBuf, file: &Path, line: usize) {
        self.limited.push((
            target,
            Warning {
                file: file.to_owned(),
                line,
                reason: "depth-limit",
            },
        ));
    }

    fn follow(&mut self, catalog: &mut Catalog, root: &Path, file: &Path, line: usize, name: &str) {
        let Some(path) = target(file, name) else {
            if looks_like_import(name) {
                self.record_warning(file, line, "outside-root", false);
            }
            return;
        };
        match catalog.classify(root, &path) {
            Target::Missing if looks_like_import(name) => {
                self.record_warning(file, line, "missing-or-excluded", false);
            }
            Target::Missing => (),
            Target::Unmeasured(_) if self.stack.len() > MAX_DEPTH => {
                self.record_limited(path, file, line);
            }
            Target::Unmeasured(reason) => self.record_warning(file, line, reason, true),
            Target::Known(resolved) => self.follow_known(catalog, root, file, line, resolved),
        }
    }

    fn follow_known(
        &mut self,
        catalog: &mut Catalog,
        root: &Path,
        file: &Path,
        line: usize,
        resolved: PathBuf,
    ) {
        if self.stack.contains(&resolved) {
            self.record_warning(file, line, "cycle", false);
            return;
        }
        if self.stack.len() > MAX_DEPTH {
            self.record_limited(resolved, file, line);
            return;
        }
        if catalog.page(root, &resolved).is_none() {
            self.record_warning(file, line, "missing-or-excluded", true);
            return;
        }
        self.visit(catalog, root, &resolved);
    }
}

#[cfg(test)]
#[path = "imports_test.rs"]
mod tests;
