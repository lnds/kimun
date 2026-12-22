//! Local file mentions in prose. The consumer decides whether to follow them.
use super::Scan;

pub(super) fn note_import(chars: &[char], start: usize, line: usize, scan: &mut Scan) {
    if start > 0 && !chars[start - 1].is_whitespace() && chars[start - 1] != '(' {
        return;
    }
    let name = import_name(&chars[start + 1..]);
    if !name.is_empty() {
        scan.imports.push((line, name));
    }
}

/// Conservative subset of @file references in prose, including escaped spaces.
fn import_name(chars: &[char]) -> String {
    let end = chars
        .iter()
        .enumerate()
        .position(|(i, c)| {
            let escaped = *c == ' ' && i > 0 && chars[i - 1] == '\\';
            c.is_whitespace() && !escaped
        })
        .unwrap_or(chars.len());
    let name: String = chars[..end].iter().collect();
    let name = name.trim_end_matches(['.', ',', ';', ':', ')', '!']);
    if name.starts_with(['"', '\'']) || !name.contains(['.', '/']) {
        return String::new();
    }
    name.replace("\\ ", " ")
}
