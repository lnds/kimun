//! Codex selects one name per directory before applying the shared byte budget.
use super::{Guide, Inventory, Session};
use crate::docs::context;
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(super) const DEFAULT_BYTES: usize = 32 * 1024;
const NAMES: [&str; 2] = ["AGENTS.override.md", "AGENTS.md"];

pub(super) fn is_guide(name: &std::ffi::OsStr) -> bool {
    NAMES
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(std::ffi::OsStr::new(candidate)))
}

fn read(inv: &Inventory, path: PathBuf, remaining: usize) -> io::Result<Guide> {
    if !inv.files.contains(&path) {
        return Ok(Guide::skipped(path, "excluded"));
    }
    if remaining == 0 {
        return Ok(Guide::skipped(path, "budget_exhausted"));
    }
    let full = inv.root.join(&path);
    if full.canonicalize()? != full {
        return Ok(Guide::skipped(path, "excluded"));
    }
    let file = File::open(full)?;
    let size = file.metadata()?.len();
    let mut bytes = Vec::new();
    file.take(remaining as u64).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let truncated = size > bytes.len() as u64;
    // The client discards blank prefixes before deducting their bytes.
    if text.trim().is_empty() {
        let status = if truncated { "truncated" } else { "empty" };
        return Ok(Guide::skipped(path, status));
    }
    let status = if truncated { "truncated" } else { "loaded" };
    Ok(Guide {
        path,
        status,
        loaded_bytes: bytes.len(),
        estimated_tokens: context::tokens(&text),
    })
}

pub(super) fn add_layer(session: &mut Session, inv: &Inventory, dir: &Path) -> io::Result<()> {
    let mut selected = false;
    for name in NAMES {
        let Some(path) = inv.candidate(dir.join(name))? else {
            continue;
        };
        let guide = if selected {
            Guide::skipped(path, "shadowed")
        } else {
            read(inv, path, session.max_bytes - session.loaded_bytes)?
        };
        selected = true;
        session.loaded_bytes += guide.loaded_bytes;
        session.estimated_tokens += guide.estimated_tokens;
        session.files.push(guide);
    }
    Ok(())
}
