//! Dart: the files the directives at the head of a source name.

use std::collections::HashMap;
use std::path::Path;

use super::graph::{EdgeKind, Found, Source};
use super::javascript::{Token, Tokens, normalize};
use super::layout::Layout;
use crate::docs::links::Resolved;
use crate::nearest::{nearest, shared_depth};

/// The files `source` imports, exports or has as parts, and the project URIs that name no file.
pub fn found(source: &Source, layout: &Layout, by_path: &HashMap<&Path, usize>) -> Found {
    let mut found = Found::default();
    for (uri, kind) in directives(&source.text) {
        match resolve(&source.path, &uri, layout, by_path) {
            Resolved::To(to) => {
                found.add(to, kind);
            }
            Resolved::Broken => {
                found.unresolved.insert(uri);
            }
            Resolved::Outside => {}
        }
    }
    found
}

/// The URIs of the `import`, `export` and `part` directives, those of conditional imports included.
fn directives(text: &str) -> Vec<(String, EdgeKind)> {
    let text = match text.strip_prefix("#!") {
        Some(script) => script.split_once('\n').map_or("", |(_, rest)| rest),
        None => text,
    };
    // Without parentheses, an annotation is a name and an `if (…)` holds no string but its URI.
    let mut depth = 0usize;
    let mut tokens = Tokens::of(text)
        .filter(move |token| {
            let outside = depth == 0;
            match token {
                Token::Punct(b'(') => depth += 1,
                Token::Punct(b')') => depth = depth.saturating_sub(1),
                _ => {}
            }
            outside && depth == 0
        })
        .peekable();

    let mut uris = Vec::new();
    loop {
        while tokens
            .next_if(|t| matches!(t, Token::Punct(b'@' | b'.')))
            .is_some()
        {
            tokens.next();
        }
        let Some(Token::Word("import" | "export" | "part" | "library")) = tokens.next() else {
            return uris;
        };
        let body: Vec<Token> = tokens
            .by_ref()
            .take_while(|t| !matches!(t, Token::Punct(b';')))
            .collect();
        // a part is compiled into its library, so naming it back is no dependency
        if matches!(body.first(), Some(Token::Word("of"))) {
            continue;
        }
        let kind = match body.iter().any(|t| matches!(t, Token::Word("deferred"))) {
            true => EdgeKind::Deferred,
            false => EdgeKind::Load,
        };
        uris.extend(body.into_iter().filter_map(|token| match token {
            Token::Str(Some(uri)) => Some((uri, kind)),
            _ => None,
        }));
    }
}

fn resolve(
    importer: &Path,
    uri: &str,
    layout: &Layout,
    by_path: &HashMap<&Path, usize>,
) -> Resolved {
    let path = match uri.strip_prefix("package:") {
        Some(uri) => {
            let (name, rest) = uri.split_once('/').unwrap_or((uri, ""));
            let packages = &layout.dart_packages;
            let named: Vec<usize> = (0..packages.len())
                .filter(|&i| packages[i].1 == name)
                .collect();
            if named.is_empty() {
                return Resolved::Outside;
            }
            nearest(&named, |i| shared_depth(&packages[i].0, importer))
                .ok()
                .and_then(|i| normalize(&packages[i].0.join("lib").join(rest)))
        }
        None if uri.contains(':') => return Resolved::Outside,
        None => normalize(&importer.with_file_name(uri)),
    };
    match path {
        Some(path) => match by_path.get(path.as_path()) {
            Some(&to) => Resolved::To(to),
            None if layout.known.contains(&path) => Resolved::Outside,
            None => Resolved::Broken,
        },
        None => Resolved::Broken,
    }
}

#[cfg(test)]
#[path = "dart_test.rs"]
mod tests;
