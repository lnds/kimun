use std::{fs, io, process::Command};

#[test]
fn a_reader_that_closes_stdout_early_ends_the_command_quietly() {
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("main.rs"), "fn main() {}\n").unwrap();

    for args in [
        &["loc", "."][..],
        &["loc", ".", "--format", "json"],
        &["score", "."],
        &["completions", "fish"],
    ] {
        // Close the only reader before spawning km, independent of scheduling and pipe size.
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        let output = Command::new(env!("CARGO_BIN_EXE_km"))
            .args(args)
            .current_dir(project.path())
            .stdout(writer)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    }
}
