//! Reader for `pubspec.yaml`, by lines and indentation.

use std::path::PathBuf;

use super::{DepTarget, Manifest, RawDep, Scope};
use crate::infra_lines::{self as lines, Format};

fn unquoted(value: &str) -> &str {
    value.trim().trim_matches(['"', '\''])
}

/// The directory of a dependency written on one line, `{path: ../core}`.
fn inline_path(value: &str) -> Option<PathBuf> {
    let entries = value.strip_prefix('{')?.strip_suffix('}')?;
    // the `path` of a nested `git: {…}` is a directory of the other repository
    if entries.contains('{') {
        return None;
    }
    entries.split(',').find_map(|entry| {
        let (key, path) = entry.split_once(':')?;
        (key.trim() == "path").then(|| PathBuf::from(unquoted(path)))
    })
}

/// Note what a top-level key declares, and give the scope of the dependencies under it, if it holds any.
fn open_section(manifest: &mut Manifest, key: &str, value: &str) -> Option<Scope> {
    match key {
        "name" => manifest.name = Some(unquoted(value).to_string()),
        "workspace" => manifest.is_workspace_root = true,
        "dependencies" => return Some(Scope::Runtime),
        "dev_dependencies" => return Some(Scope::Dev),
        _ => {}
    }
    None
}

/// Read a `pubspec.yaml`: a dependency is local by its `path`, or by the name of a package of the repository.
pub fn read(source: &str) -> Manifest {
    let mut manifest = Manifest::default();
    let mut section = None;
    // The indentation of the names of a section, and of what each name holds.
    let (mut names, mut fields) = (None, None);
    for line in lines::split(source, Format::Yaml) {
        let Some((key, value)) = line.code.trim().split_once(':') else {
            continue;
        };
        let value = value.trim();
        let indent = line.code.len() - line.code.trim_start().len();
        if indent == 0 {
            (names, fields) = (None, None);
            section = open_section(&mut manifest, key, value);
            continue;
        }
        let Some(scope) = section else { continue };
        if indent == *names.get_or_insert(indent) {
            fields = None;
            let target = inline_path(value).map_or_else(
                || DepTarget::Name(unquoted(key).to_string()),
                DepTarget::Path,
            );
            manifest.deps.push(RawDep { target, scope });
        } else if indent == *fields.get_or_insert(indent)
            && key == "path"
            && let Some(dep) = manifest.deps.last_mut()
        {
            dep.target = DepTarget::Path(PathBuf::from(unquoted(value)));
        }
    }
    manifest
}

#[cfg(test)]
#[path = "pubspec_test.rs"]
mod tests;
