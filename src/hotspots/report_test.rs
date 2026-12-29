use super::*;
use std::path::PathBuf;

fn sample_files() -> Vec<FileHotspot> {
    vec![
        FileHotspot {
            path: PathBuf::from("src/foo.rs"),
            language: "Rust".to_string(),
            commits: 42,
            complexity: 34,
            metric: "indent",
            score: 42 * 34,
        },
        FileHotspot {
            path: PathBuf::from("src/bar.rs"),
            language: "Rust".to_string(),
            commits: 10,
            complexity: 3,
            metric: "indent",
            score: 10 * 3,
        },
    ]
}

#[test]
fn the_label_is_the_metric_the_files_share() {
    let mut files = sample_files();
    assert_eq!(complexity_label(shared_metric(&files)), "Total Indent");
    files.iter_mut().for_each(|f| f.metric = "lines");
    assert_eq!(complexity_label(shared_metric(&files)), "Lines");
    files[0].metric = "cogcom";
    assert_eq!(shared_metric(&files), "mixed");
    assert_eq!(complexity_label("cogcom"), "Cognitive");
}
