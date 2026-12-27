use super::*;

fn velocity_row(path: &str, recent: u64, previous: u64) -> VelocityRow {
    VelocityRow {
        path: path.to_string(),
        recent,
        previous,
        delta_per_week: (recent as f64 - previous as f64),
        days: 14,
        anchor: 1_700_000_000,
    }
}

fn fix_row(path: &str, commits: u64, fix_commits: u64) -> FixRow {
    FixRow {
        path: path.to_string(),
        commits,
        fix_commits,
        fix_share: fix_commits as f64 / commits as f64,
        fix_ids: vec!["0123456789abcdef".to_string()],
    }
}

#[test]
fn empty_reports() {
    print_table_velocity(&[], 0, 14, 0, 0, 0);
    print_table_fixes(&[], 0);
    print_short_velocity(&[], 14);
    print_short_fixes(&[]);
    print_terse(None);
}

#[test]
fn reports_with_rows() {
    let rows = vec![velocity_row("src/a.rs", 5, 2)];
    print_table_velocity(&rows, rows.len(), 14, 100, 200, 300);
    print_short_velocity(&rows, 14);
    print_json_velocity(&rows).unwrap();
    print_terse(Some("src/a.rs"));

    let fixes = vec![fix_row("src/a.rs", 10, 3)];
    print_table_fixes(&fixes, fixes.len());
    print_short_fixes(&fixes);
    print_json_fixes(&fixes).unwrap();
}
