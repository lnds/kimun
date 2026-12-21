use std::io::Cursor;
use std::path::Path;

use super::*;
use crate::lang::counter::classify_reader;
use crate::lang::language::detect;

/// The lines of code of `source` that are left once its imports are out.
fn left(file: &str, source: &str) -> Vec<String> {
    let spec = detect(Path::new(file)).unwrap();
    let lines: Vec<String> = source.lines().map(str::to_string).collect();
    let kinds = classify_reader(Cursor::new(source), spec);
    let kinds = without_imports(&lines, &kinds, spec);
    lines
        .iter()
        .zip(kinds)
        .filter(|(_, kind)| *kind == LineKind::Code)
        .map(|(line, _)| line.trim().to_string())
        .collect()
}

#[test]
fn go_blocks_and_single_imports_are_left_out() {
    let source = "package a\nimport \"fmt\"\nimport _ \"embed\"\nimport log \"example.com/log\"\nimport (\n\t\"context\" // why )\n\n\tuuid \"github.com/google/uuid\"\n)\nfunc f() {}\n";
    assert_eq!(left("a.go", source), ["package a", "func f() {}"]);
}

#[test]
fn rust_use_declarations_are_left_out_over_their_lines() {
    let source = "use std::fs;\npub(crate) use a::{\n    b,\n    c::{d, e},\n};\npub use f::G;\nextern crate serde;\nfn used() {}\npub fn user() {}\n";
    assert_eq!(left("a.rs", source), ["fn used() {}", "pub fn user() {}"]);
}

#[test]
fn java_and_kotlin_imports_are_left_out() {
    let java = "package a;\nimport java.util.List;\nimport static a.B.c;\nclass A {}\n";
    assert_eq!(left("A.java", java), ["package a;", "class A {}"]);
    let kotlin = "import a.b.C\nimport a.b.D as E\nval importance = 1\n";
    assert_eq!(left("a.kt", kotlin), ["val importance = 1"]);
}

#[test]
fn python_imports_are_left_out_with_their_continuations() {
    let source = "import os, sys\nfrom a.b import (\n    c,\n    d,\n)\nfrom e import f, \\\n    g\nfrom . import h\ndef run():\n    import json\n    return json\n";
    assert_eq!(left("a.py", source), ["def run():", "return json"]);
}

#[test]
fn script_imports_are_left_out() {
    let source = "import fs from 'fs'\nimport \"./side\";\nimport {\n  a,\n  b,\n} from \"./c\"\nimport type { T } from './t';\nimport * as d\n  from 'd'\nimport e = F.G;\nconst h = 1\n";
    assert_eq!(left("a.ts", source), ["const h = 1"]);
    assert_eq!(
        left("a.js", "import x from 'x'\nrun(x)\n"),
        ["run(x)"],
        "a declaration without `;` ends with its specifier"
    );
}

#[test]
fn script_import_expressions_are_code() {
    let source = "import('./lazy').then(run);\nimport.meta.hot?.accept();\n";
    assert_eq!(
        left("a.js", source),
        ["import('./lazy').then(run);", "import.meta.hot?.accept();"]
    );
}

#[test]
fn an_import_quoted_in_a_literal_is_code() {
    let source = "const snippet = `\nimport a from 'a'\n`;\n";
    assert_eq!(left("a.js", source).len(), 3);
}

#[test]
fn other_languages_keep_every_line() {
    assert_eq!(
        left("a.c", "#include <stdio.h>\nint a;\n"),
        ["#include <stdio.h>", "int a;"]
    );
}
