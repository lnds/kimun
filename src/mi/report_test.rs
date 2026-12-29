use super::*;

fn sample_files() -> Vec<FileMIMetrics> {
    vec![
        FileMIMetrics {
            path: PathBuf::from("src/foo.rs"),
            language: "Rust".to_string(),
            metrics: MIMetrics {
                halstead_volume: 2298.5,
                cyclomatic_complexity: 15,
                loc: 120,
                mi_score: 35.2,
                level: MILevel::Green,
            },
        },
        FileMIMetrics {
            path: PathBuf::from("src/bar.rs"),
            language: "Rust".to_string(),
            metrics: MIMetrics {
                halstead_volume: 348.4,
                cyclomatic_complexity: 3,
                loc: 25,
                mi_score: 62.1,
                level: MILevel::Green,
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
