//! `km` (Kimün) — a CLI tool for comprehensive code metrics analysis.
//!
//! The dispatch pattern is uniform: parse CLI args with `clap`, resolve
//! the target path (defaulting to "."), and delegate to the module's `run()`
//! function. All errors are printed to stderr and cause exit code 1.

/// Code age analysis: Active / Stale / Frozen classification by last git modification.
mod age;
mod ai;
mod at_ref;
/// Author summary: per-author ownership, lines, languages, last active date.
mod authors;
mod branches;
mod case_fold;
/// Code churn analysis: pure change frequency per file from git history.
mod churn;
/// CLI argument definitions using `clap` derive macros.
mod cli;
mod cli_help;
mod code_text;
mod code_view;
/// Cognitive complexity analysis (SonarSource, 2017).
mod cogcom;
/// Project-level configuration loaded from `.kimun.toml`.
mod config;
/// Cyclomatic complexity analysis (per-file and per-function).
mod cycom;
mod deps;
mod detection;
mod docs;
mod dups;
mod file_tree;
mod git;
mod hal;
mod hotspots;
mod html;
mod impact;
mod imports;
mod indent;
mod infra;
mod infra_lines;
mod init;
mod kind;
mod knowledge;
mod lang;
/// Lines of code counting with FSM-based line classification.
mod loc;
mod map;
mod mi;
mod miv;
mod nearest;
mod on_kind;
mod options;
/// Projects of a repository and their dependencies, read from manifests.
mod parallel;
mod projects;
mod report;
/// Shared report formatting utilities (separators, path widths, JSON output).
mod report_helpers;
mod run;
mod rust_literals;
mod score;
mod smells;
/// Multi-line string interior detection, shared by the metric analyzers.
mod string_mask;
mod tc;
mod test_blocks;
mod util;
mod walk;

use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use clap_complete::{Shell, generate};

use cli::{AiCommands, Cli, Commands, ScoreCommands};
use run::{maybe_list_excluded, run_command};
use walk::WalkConfig;

/// Build filter, handle `--list-excluded`, then run a walk-based command.
///
/// Exposes `$output` (`OutputMode`) and `$cfg` (`WalkConfig`) inside `$body`.
///
/// The `$output` identifier is explicit in the call site pattern so that Rust's
/// macro hygiene allows it to be referenced inside `$body`.
macro_rules! dispatch {
    ($common:expr, |$cfg:ident, $output:ident| $body:expr) => {{
        let _c = $common;
        let include_tests = _c.include_tests;
        let $output = _c.format;
        let filter = _c.exclude_filter();
        maybe_list_excluded(&_c.path, include_tests, &filter, _c.list_excluded());
        run_command(_c.path, |t| {
            let $cfg = WalkConfig::new(t, include_tests, &filter);
            $body
        })
    }};
}

/// Tell blame whether to follow the lines copied between files: unless
/// `--no-copies` is given or `[blame] copies` is false.
fn blame_copies(no_copies: bool) {
    let config = config::KimunConfig::load();
    git::set_blame_copies(config.blame.follows_copies(no_copies));
}

/// What `km tc` was given besides the common arguments.
struct TcArgs {
    top: Option<usize>,
    sort_by: String,
    since: Option<String>,
    min_degree: Option<usize>,
    min_strength: Option<f64>,
    min_shared: usize,
    max_changeset: usize,
    across: bool,
}

fn dispatch_tc(common: cli::CommonArgs, args: TcArgs) {
    let cfg = config::KimunConfig::load();
    let filter = common.exclude_args.exclude_filter();
    run_command(common.path, |t| {
        tc::run(
            t,
            &tc::TcOptions {
                output: common.format,
                include_tests: common.include_tests,
                top: args.top,
                sort_by: &args.sort_by,
                since: args.since.as_deref(),
                min_degree: cfg.tc.resolve_min_degree(args.min_degree),
                min_strength: cfg.tc.resolve_min_strength(args.min_strength),
                min_shared: args.min_shared,
                max_changeset: args.max_changeset,
                filter: &filter,
                across: args.across,
            },
        )
    });
}

/// Dispatch the `smells` subcommand. Supports three modes: `--since-ref`,
/// explicit `--files`, or a full directory walk.
fn dispatch_smells(
    common: cli::CommonArgs,
    top: Option<usize>,
    max_lines: Option<usize>,
    max_params: Option<usize>,
    files: Vec<PathBuf>,
    since_ref: Option<String>,
) {
    let cfg = config::KimunConfig::load();
    let max_lines = cfg.smells.resolve_max_lines(max_lines);
    let max_params = cfg.smells.resolve_max_params(max_params);
    let include_tests = common.include_tests;
    let output = common.format;
    let filter = common.exclude_filter();
    maybe_list_excluded(&common.path, include_tests, &filter, common.list_excluded());
    run_command(common.path, |t| {
        if let Some(ref git_ref) = since_ref {
            let git_repo =
                git::GitRepo::open(t).map_err(|e| format!("not a git repository: {e}"))?;
            let changed = git_repo.files_changed_since(git_ref)?;
            smells::run_on_files(&changed, output, top, max_lines, max_params, !include_tests)
        } else if !files.is_empty() {
            smells::run_on_files(&files, output, top, max_lines, max_params, !include_tests)
        } else {
            let cfg = WalkConfig::new(t, include_tests, &filter);
            smells::run(&cfg, output, top, max_lines, max_params)
        }
    });
}

/// Whether `km score` was asked for the experimental model, and where to write
/// its badge.
struct ScoreExtras {
    experimental: bool,
    badge: Option<PathBuf>,
}

/// Dispatch `score` (no subcommand). Parses `--fail-below` early so errors
/// surface before analysis runs, then delegates to `run_diff` or `run`.
fn dispatch_score(
    common: cli::CommonArgs,
    args: score::ScoreArgs,
    extras: ScoreExtras,
    trend: Option<String>,
    mut gate: score::ScoreGate,
    fail_below: Option<String>,
) {
    let kcfg = config::KimunConfig::load();
    let bottom = args.bottom;
    let min_lines = kcfg.dups.resolve_min_lines(args.min_lines);
    let model = kcfg.score.resolve_model(args.model);
    let fail_below = kcfg.score.resolve_fail_below(fail_below);
    gate.fail_below = match fail_below {
        Some(ref s) => match score::analyzer::Grade::parse(s) {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("error: --fail-below: {e}");
                std::process::exit(1);
            }
        },
        None => None,
    };
    dispatch!(common, |cfg, output| {
        let cfg = WalkConfig {
            include_imports: args.include_imports,
            ..cfg
        };
        if extras.experimental {
            score::experimental::run(&cfg, output, bottom, min_lines)
        } else if let Some(ref git_ref) = trend {
            score::run_diff(&cfg, git_ref, output, bottom, min_lines, &model, gate)
        } else {
            score::run(
                &cfg,
                output,
                bottom,
                min_lines,
                &model,
                extras.badge.as_deref(),
            )
        }
    });
}

/// Dispatch the `ai` subcommand and its nested commands.
fn dispatch_ai(command: AiCommands) {
    match command {
        AiCommands::Analyze {
            provider,
            path,
            model,
            output,
        } => run_command(path, |t| {
            ai::run(&provider, t, model.as_deref(), output.as_deref())
        }),
        AiCommands::Skill {
            provider,
            with_permissions,
        } => {
            if let Err(err) = ai::skill::install(&provider, with_permissions) {
                eprintln!("error: {err}");
                std::process::exit(1);
            }
        }
        AiCommands::Permissions { provider } => {
            if provider != "claude" {
                eprintln!("error: Unsupported provider: {provider}. Supported: claude");
                std::process::exit(1);
            }
            let repo = git2::Repository::discover(".").expect("Could not find a git repository");
            let workdir = repo
                .workdir()
                .expect("Could not determine repository working directory");
            if let Err(err) = ai::permissions::install(workdir) {
                eprintln!("error: {err}");
                std::process::exit(1);
            }
        }
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Loc {
            common,
            verbose,
            by_author,
            no_copies,
        } => dispatch!(common, |cfg, output| {
            blame_copies(no_copies);
            if by_author {
                loc::run_by_author(&cfg, output)
            } else {
                loc::run(&cfg, verbose, output)
            }
        }),
        Commands::Dups {
            common,
            report,
            show_all,
            min_lines,
            include_imports,
            max_duplicates,
            max_dup_ratio,
            fail_on_increase,
        } => {
            let kcfg = config::KimunConfig::load();
            let min_lines = kcfg.dups.resolve_min_lines(min_lines);
            let max_duplicates = kcfg.dups.resolve_max_duplicates(max_duplicates);
            let max_dup_ratio = kcfg.dups.resolve_max_dup_ratio(max_dup_ratio);
            dispatch!(common, |cfg, output| {
                let gate = dups::DupsGate {
                    max_duplicates,
                    max_dup_ratio,
                    fail_on_increase: fail_on_increase.clone(),
                };
                let cfg = WalkConfig {
                    include_imports,
                    ..cfg
                };
                dups::run(&cfg, min_lines, report, show_all, output, gate)
            })
        }
        Commands::Indent { common } => {
            dispatch!(common, |cfg, output| indent::run(&cfg, output))
        }
        Commands::Hal {
            common,
            top,
            sort_by,
        } => {
            dispatch!(common, |cfg, output| hal::run(&cfg, output, top, &sort_by))
        }
        Commands::Cycom {
            common,
            min_complexity,
            top,
            per_function,
            sort_by,
        } => {
            dispatch!(common, |cfg, output| {
                cycom::run(&cfg, output, min_complexity, top, per_function, &sort_by)
            })
        }
        Commands::Cogcom {
            common,
            min_complexity,
            top,
            per_function,
            sort_by,
        } => {
            dispatch!(common, |cfg, output| {
                cogcom::run(&cfg, output, min_complexity, top, per_function, &sort_by)
            })
        }
        Commands::Mi {
            common,
            top,
            sort_by,
        } => {
            dispatch!(common, |cfg, output| mi::run(&cfg, output, top, &sort_by))
        }
        Commands::Report {
            common,
            top,
            min_lines,
            full,
        } => {
            let kcfg = config::KimunConfig::load();
            let min_lines = kcfg.dups.resolve_min_lines(min_lines);
            let effective_top = if full { usize::MAX } else { top };
            dispatch!(common, |cfg, output| report::run(
                &cfg,
                output,
                effective_top,
                min_lines
            ))
        }
        Commands::Miv {
            common,
            top,
            sort_by,
        } => {
            dispatch!(common, |cfg, output| miv::run(&cfg, output, top, &sort_by))
        }
        Commands::Churn {
            common,
            top,
            sort_by,
            since,
        } => {
            dispatch!(common, |cfg, output| churn::run(
                &cfg,
                output,
                top,
                &sort_by,
                since.as_deref()
            ))
        }
        Commands::Hotspots {
            common,
            top,
            sort_by,
            since,
            complexity,
        } => {
            let kcfg = config::KimunConfig::load();
            let complexity = kcfg.hotspots.resolve_complexity(complexity);
            dispatch!(common, |cfg, output| {
                hotspots::run(&cfg, output, top, &sort_by, since.as_deref(), &complexity)
            })
        }
        Commands::Age {
            common,
            active_days,
            frozen_days,
            sort_by,
            status,
        } => {
            let kcfg = config::KimunConfig::load();
            let active_days = kcfg.age.resolve_active_days(active_days);
            let frozen_days = kcfg.age.resolve_frozen_days(frozen_days);
            dispatch!(common, |cfg, output| {
                age::run(
                    &cfg,
                    output,
                    active_days,
                    frozen_days,
                    &sort_by,
                    status.as_deref(),
                )
            })
        }
        Commands::Knowledge {
            common,
            top,
            sort_by,
            since,
            risk_only,
            summary,
            bus_factor,
            bus_factor_threshold,
            author,
            no_copies,
        } => {
            blame_copies(no_copies);
            dispatch!(common, |cfg, output| {
                knowledge::run(
                    &cfg,
                    &knowledge::KnowledgeOptions {
                        output,
                        top,
                        sort_by: &sort_by,
                        since: since.as_deref(),
                        risk_only,
                        summary,
                        bus_factor,
                        bus_factor_threshold,
                        author: author.as_deref(),
                    },
                )
            })
        }
        Commands::Deps { common, args } => {
            dispatch!(common, |cfg, output| deps::run(&cfg, output, &args))
        }
        Commands::Map {
            common,
            html,
            color_by,
            since,
        } => {
            let opts = map::Options {
                html: html.as_deref(),
                color_by,
                since: since.as_deref(),
            };
            blame_copies(false);
            dispatch!(common, |cfg, output| map::run(&cfg, output, &opts))
        }
        Commands::Authors {
            common,
            since,
            no_copies,
        } => {
            blame_copies(no_copies);
            dispatch!(common, |cfg, output| authors::run(
                &cfg,
                output,
                since.as_deref()
            ))
        }
        Commands::Tc {
            common,
            top,
            sort_by,
            since,
            min_degree,
            min_strength,
            min_shared,
            max_changeset,
            across,
        } => dispatch_tc(
            common,
            TcArgs {
                top,
                sort_by,
                since,
                across,
                min_degree,
                min_strength,
                min_shared,
                max_changeset,
            },
        ),
        Commands::Impact(args) => {
            let options = impact::options(&args);
            run_command(args.path, |t| impact::run(t, &options))
        }
        Commands::Smells {
            common,
            top,
            max_lines,
            max_params,
            files,
            since_ref,
        } => dispatch_smells(common, top, max_lines, max_params, files, since_ref),
        Commands::Score {
            subcommand: None,
            common,
            args,
            experimental,
            trend,
            fail_if_worse,
            gate_tolerance,
            gate_scope,
            fail_below,
            badge,
        } => dispatch_score(
            common,
            args,
            ScoreExtras {
                experimental,
                badge,
            },
            trend,
            score::ScoreGate {
                max_drop: fail_if_worse
                    .then(|| gate_tolerance.unwrap_or(gate_scope.default_tolerance())),
                scope: gate_scope,
                fail_below: None,
            },
            fail_below,
        ),
        Commands::Score {
            subcommand:
                Some(ScoreCommands::Diff {
                    git_ref,
                    path,
                    format,
                    include_tests,
                    exclude_args,
                    args,
                }),
            ..
        } => {
            let kcfg = config::KimunConfig::load();
            let min_lines = kcfg.dups.resolve_min_lines(args.min_lines);
            let model = kcfg.score.resolve_model(args.model);
            let filter = exclude_args.exclude_filter();
            maybe_list_excluded(&path, include_tests, &filter, exclude_args.list_excluded);
            run_command(path, |t| {
                let cfg = WalkConfig {
                    include_imports: args.include_imports,
                    ..WalkConfig::new(t, include_tests, &filter)
                };
                score::run_diff(
                    &cfg,
                    &git_ref,
                    format,
                    args.bottom,
                    min_lines,
                    &model,
                    score::ScoreGate::default(),
                )
            })
        }
        Commands::Docs { command } => docs::dispatch(command),
        Commands::Infra { command } => infra::dispatch(command),
        Commands::Ai { command } => dispatch_ai(command),
        Commands::Init { path, yes } => run_command(path, |t| init::run(t, yes)),
        Commands::Completions { shell } => {
            write_completions(shell, &mut std::io::stdout());
        }
    }
}

/// Generate shell completions for `km` into `buf`.
pub fn write_completions(shell: Shell, buf: &mut impl std::io::Write) {
    let mut cmd = Cli::command();
    generate(shell, &mut cmd, "km", buf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completions_zsh_starts_with_compdef() {
        let mut buf = Vec::new();
        write_completions(Shell::Zsh, &mut buf);
        let out = String::from_utf8(buf).unwrap();
        assert!(
            out.starts_with("#compdef km"),
            "zsh script should start with #compdef km"
        );
    }

    #[test]
    fn completions_bash_and_fish_contain_km() {
        for shell in [Shell::Bash, Shell::Fish] {
            let mut buf = Vec::new();
            write_completions(shell, &mut buf);
            let out = String::from_utf8(buf).unwrap();
            assert!(out.contains("km"), "{shell} completion should reference km");
        }
    }

    #[test]
    fn completions_zsh_includes_subcommands() {
        let mut buf = Vec::new();
        write_completions(Shell::Zsh, &mut buf);
        let out = String::from_utf8(buf).unwrap();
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
