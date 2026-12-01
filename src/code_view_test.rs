use super::*;

#[test]
fn a_code_view_is_read_once_and_is_the_view_of_its_lines() {
    let spec = crate::lang::language::detect(std::path::Path::new("a.rs")).unwrap();
    let lines: Vec<String> = ["let a = \"x // y\"; // note", "// only a comment", ""]
        .map(String::from)
        .to_vec();
    let kinds = vec![LineKind::Code, LineKind::Comment, LineKind::Blank];
    let code = CodeView::of(&lines, &kinds, spec);
    let (view, view_kinds) = code_view(&lines, &kinds, spec);
    assert_eq!(code.read(), (&view[..], &view_kinds[..]));
    // The second read hands the same lines, not a view read again.
    assert!(std::ptr::eq(code.read().0, code.read().0));
    assert_eq!(code.lines, &lines[..]);
}
