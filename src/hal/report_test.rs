use super::*;

fn sample_files() -> Vec<FileHalsteadMetrics> {
    vec![
        FileHalsteadMetrics {
            path: PathBuf::from("src/foo.rs"),
            language: "Rust".to_string(),
            metrics: HalsteadMetrics {
                distinct_operators: 25,
                distinct_operands: 42,
                total_operators: 150,
                total_operands: 230,
                vocabulary: 67,
                length: 380,
                volume: 2298.5,
                difficulty: 68.45,
                effort: 157331.0,
                bugs: 0.77,
                time: 8740.6,
            },
        },
        FileHalsteadMetrics {
            path: PathBuf::from("src/bar.rs"),
            language: "Rust".to_string(),
            metrics: HalsteadMetrics {
                distinct_operators: 10,
                distinct_operands: 15,
                total_operators: 30,
                total_operands: 45,
                vocabulary: 25,
                length: 75,
                volume: 348.4,
                difficulty: 15.0,
                effort: 5226.0,
                bugs: 0.12,
                time: 290.3,
            },
        },
    ]
}

#[test]
fn print_report_does_not_panic() {
    print_report(&sample_files(), usize::MAX);
}

#[test]
fn print_report_empty() {
    print_report(&[], usize::MAX);
}

#[test]
fn print_json_does_not_panic() {
    print_json(&sample_files()).unwrap();
}

#[test]
fn format_time_seconds() {
    assert_eq!(format_time(45.0), "45s");
    assert_eq!(format_time(0.0), "0s");
    assert_eq!(format_time(59.9), "60s");
}

#[test]
fn format_time_minutes() {
    assert_eq!(format_time(60.0), "1m 0s");
    assert_eq!(format_time(90.0), "1m 30s");
    assert_eq!(format_time(3599.0), "59m 59s");
}

#[test]
fn format_time_hours() {
    assert_eq!(format_time(3600.0), "1h 0m");
    assert_eq!(format_time(7200.0), "2h 0m");
    assert_eq!(format_time(86399.0), "23h 60m");
}

#[test]
fn format_time_days() {
    assert_eq!(format_time(86400.0), "1d 0h");

    let s = format_time(172800.0); // 2 days
    assert_eq!(s, "2d 0h");

    assert_eq!(format_time(90000.0), "1d 1h"); // 1 day + 1 hour
}
