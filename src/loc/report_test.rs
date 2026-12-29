use super::*;

fn language(name: &str, code: usize) -> LanguageReport {
    LanguageReport {
        name: name.to_string(),
        files: 1,
        blank: 0,
        comment: 0,
        code,
    }
}

#[test]
fn languages_that_tie_come_by_name() {
    let mut reports = vec![
        language("Python", 14),
        language("Ruby", 100),
        language("Perl", 14),
    ];
    sort_languages(&mut reports);
    let names: Vec<&str> = reports.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Ruby", "Perl", "Python"]);
}

#[test]
fn authors_that_tie_come_by_identity() {
    let author = |name: &str, identity: &str, code| AuthorReport {
        name: name.to_string(),
        email: identity.to_string(),
        files: 1,
        blank: 0,
        comment: 0,
        code,
    };
    // By name they would come ana, bo; by identity, bo comes first.
    let mut reports = vec![
        author("ana", "z@x.org", 2),
        author("bo", "a@x.org", 2),
        author("cy", "m@x.org", 5),
    ];
    sort_authors(&mut reports);
    let who: Vec<&str> = reports.iter().map(|r| r.email.as_str()).collect();
    assert_eq!(who, ["m@x.org", "a@x.org", "z@x.org"]);
}

#[test]
fn sep_width_matches_row_width() {
    // SEP_WIDTH must equal the rendered width of a data row so the separator
    // aligns with the content (regression for off-by-one where SEP_WIDTH was 68
    // but rows were 69 chars wide).
    let row = format!(
        " {:<COL_LANG$} {:>COL_FILES$} {:>COL_NUM$} {:>COL_NUM$} {:>COL_NUM$}",
        "Language", "Files", "Blank", "Comment", "Code"
    );
    assert_eq!(row.len(), SEP_WIDTH);
}
