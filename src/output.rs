//! A reader like `head` can finish before the report does. Handle that at
//! stdout alone, so errors writing files or talking to child processes still surface.

use std::io::{self, Write};

use clap::CommandFactory;
use clap_complete::{Shell, generate};

use crate::cli::Cli;

pub fn check(result: io::Result<()>) {
    if let Err(err) = result {
        if err.kind() == io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
        eprintln!("error: writing to stdout: {err}");
        std::process::exit(1);
    }
}

pub fn completions(shell: Shell) {
    check(io::stdout().write_all(&completion_script(shell)));
}

// The fish generator can panic on a write error even in try_generate.
fn completion_script(shell: Shell) -> Vec<u8> {
    let mut script = Vec::new();
    generate(shell, &mut Cli::command(), "km", &mut script);
    script
}

// Keep libtest's output capture for unit tests. The pipe test runs the binary.
#[cfg(not(test))]
macro_rules! print {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        $crate::output::check(write!(std::io::stdout(), $($arg)*));
    }};
}

#[cfg(not(test))]
macro_rules! println {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        $crate::output::check(writeln!(std::io::stdout(), $($arg)*));
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completions_zsh_starts_with_compdef() {
        let out = String::from_utf8(completion_script(Shell::Zsh)).unwrap();
        assert!(
            out.starts_with("#compdef km"),
            "zsh script should start with #compdef km"
        );
    }

    #[test]
    fn completions_bash_and_fish_contain_km() {
        for shell in [Shell::Bash, Shell::Fish] {
            let out = String::from_utf8(completion_script(shell)).unwrap();
            assert!(out.contains("km"), "{shell} completion should reference km");
        }
    }

    #[test]
    fn completions_zsh_includes_subcommands() {
        let out = String::from_utf8(completion_script(Shell::Zsh)).unwrap();
        for cmd in [
            "loc",
            "dups",
            "score",
            "knowledge",
            "hotspots",
            "smells",
            "completions",
        ] {
            assert!(
                out.contains(cmd),
                "zsh completion missing subcommand: {cmd}"
            );
        }
    }
}
