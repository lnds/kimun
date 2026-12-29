use super::*;
use crate::lang::counter::LineKind;

fn python_markers() -> &'static CognitiveMarkers {
    super::super::markers::cognitive_markers_for("Python").unwrap()
}

#[test]
fn function_like_define_macro_not_treated_as_function() {
    // A function-like `#define NAME(args) body` must not be taken for a function.
    let src = "#define TRACE_ALLOC(name) trace_record(name)\n\
               #define TRACE_FREE(name)  trace_record(name)\n\
               static int classify(int x) {\n\
               if (x < 0) return -1;\n\
               else if (x == 0) return 0;\n\
               return 1;\n\
               }\n";
    let lines: Vec<String> = src.lines().map(String::from).collect();
    let kinds = vec![LineKind::Code; lines.len()];
    let m = super::super::markers::cognitive_markers_for("C").unwrap();
    let code_lines = detection::code_lines(&lines, &kinds, m);
    let functions = detect_functions(&lines, &code_lines, m);
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0].name, "classify");
    assert!(functions[0].complexity > 0);
}

#[test]
fn detect_python_functions() {
    let lines: Vec<String> = "def foo():\n    bar()\n\ndef baz():\n    qux()\n"
        .lines()
        .map(String::from)
        .collect();
    let mut kinds = vec![LineKind::Code; lines.len()];
    kinds[2] = LineKind::Blank;
    let code_lines = detection::code_lines(&lines, &kinds, python_markers());

    let functions = detect_functions(&lines, &code_lines, python_markers());
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0].name, "foo");
    assert_eq!(functions[1].name, "baz");
}
