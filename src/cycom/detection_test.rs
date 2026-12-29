use super::*;

#[test]
fn extract_name_pointer_return_type() {
    let m = crate::cycom::markers::markers_for("C").unwrap();
    assert_eq!(
        extract_function_name("char *get_name(int id) {", m),
        "get_name"
    );
}

#[test]
fn extract_name_anonymous_fallback() {
    let m = crate::cycom::markers::markers_for("C").unwrap();
    assert_eq!(extract_function_name("something_weird {", m), "<anonymous>");
}

#[test]
fn extract_name_macro_like() {
    let m = crate::cycom::markers::markers_for("C").unwrap();
    assert_eq!(
        extract_function_name("DEFINE_TEST(my_test) {", m),
        "DEFINE_TEST"
    );
}
