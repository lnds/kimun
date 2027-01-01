use std::collections::HashSet;
use std::path::PathBuf;

use super::*;

fn load(uri: &str) -> (String, EdgeKind) {
    (uri.to_string(), EdgeKind::Load)
}

#[test]
fn directives_are_read_up_to_the_first_declaration() {
    let source = r#"#!/usr/bin/env dart
// import 'commented.dart';
@TestOn('browser')
library;

import 'dart:async';
import "a.dart" as a show B, C hide D;
import 'stub.dart'
    if (dart.library.io) 'io.dart'
    if (dart.library.js_interop == 'true') 'web.dart';
import 'heavy.dart' deferred as heavy;
@Deprecated('use b')
export 'b.dart';
part 'c.g.dart';

const text = '''
import 'quoted.dart';
''';
"#;
    let expected = vec![
        load("dart:async"),
        load("a.dart"),
        load("stub.dart"),
        load("io.dart"),
        load("web.dart"),
        ("heavy.dart".to_string(), EdgeKind::Deferred),
        load("b.dart"),
        load("c.g.dart"),
    ];
    assert_eq!(directives(source), expected);
}

#[test]
fn a_part_does_not_depend_on_its_library() {
    assert_eq!(directives("part of 'lib.dart';\n"), vec![]);
    assert_eq!(directives("part of acme.shop;\n"), vec![]);
}

#[test]
fn uris_lead_to_files_through_the_packages_of_the_repository() {
    let package = |dir: &str, name: &str| (PathBuf::from(dir), name.to_string());
    let layout = Layout {
        dart_packages: vec![
            package("app", "app"),
            package("sdk/core", "core"),
            package("old/one/core", "twice"),
            package("old/two/core", "twice"),
        ],
        known: HashSet::from([PathBuf::from("app/lib/skipped.dart")]),
        ..Layout::default()
    };
    let files = ["app/lib/model.dart", "sdk/core/lib/b.dart"];
    let by_path = files
        .iter()
        .enumerate()
        .map(|(i, f)| (Path::new(*f), i))
        .collect();
    let resolved = |uri| resolve(Path::new("app/lib/ui/home.dart"), uri, &layout, &by_path);

    assert_eq!(resolved("../model.dart"), Resolved::To(0));
    assert_eq!(resolved("package:app/model.dart"), Resolved::To(0));
    assert_eq!(resolved("package:core/b.dart"), Resolved::To(1));
    assert_eq!(resolved("package:app/gone.dart"), Resolved::Broken);
    assert_eq!(resolved("package:twice/a.dart"), Resolved::Broken);
    assert_eq!(resolved("package:app/skipped.dart"), Resolved::Outside);
    assert_eq!(resolved("package:flutter/material.dart"), Resolved::Outside);
    assert_eq!(resolved("dart:io"), Resolved::Outside);
}
