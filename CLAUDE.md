# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Test Commands

```bash
cargo build                  # build debug binary
cargo build --release        # build release binary
cargo test                   # run all tests
cargo test <test_name>       # run a single test, e.g. cargo test haskell_arrow_not_comment
cargo fmt                    # format code — always run before clippy
cargo clippy                 # lint — must pass with zero warnings before committing
cargo tarpaulin --out stdout # coverage report (currently ~92%)
cargo run --bin km -- loc    # run on current directory
cargo run --bin km -- loc src/  # run on specific path
```

The binary is named `km` (configured in `[[bin]]` in Cargo.toml). After `cargo install --path .` it installs as `km`.

## Architecture

CLI tool for code metrics: lines of code (like `cloc`), duplicate detection, Halstead complexity, cyclomatic complexity, cognitive complexity, indentation analysis, Maintainability Index, code smells, hotspots, temporal coupling, knowledge maps, code churn, file age, and an overall health score. Built around a character-level finite state machine for line classification.

### Shared: `src/lang/`

What every command reads a source file with: the languages and the classifier of lines. `util`, `walk`, `test_blocks` and every analyzer use it; it uses nothing of the crate.

- **`language.rs`** — `LanguageSpec` struct + `lang!` macro defining 40+ languages. Detection by filename, extension, or shebang. Each spec declares: line comment markers, block comment delimiters, nesting support, string delimiter rules, pragma syntax, and exception characters for comment detection.

- **`counter.rs`** — FSM with states `Normal`, `InString(StringKind)`, `InBlockComment(block, depth)`, `InDocAttribute(Option<StringKind>)`, `InDocString(StringKind)`, `InHeredoc(Heredoc)`. Processes files line-by-line via `BufReader` (`is_binary_reader` skips binary files), classifying each line as blank/comment/code. Bytes that are not UTF-8 are replaced, so a Latin-1 or Windows-1252 source is read whole. A byte order mark at its start is no text of it (`without_bom`, as cloc drops it): the classifier, `util::read_and_classify`, `util::read_lossy` and `GitRepo::files_at` read past it. Mixed lines (code + comment) count as code. In code it runs over the bytes at which nothing may open (`triggers.rs`: `Triggers::of` marks, per language, the first byte of every literal and comment `fsm::step_normal` looks for; one added there goes in the table too, and `triggers_test.rs` checks every language against it). Key design decisions:
  - Literals are read through `literals/` (shared with `code_text`): `syntax.rs` says what each language writes beyond its spec, `openers.rs` where a literal opens and what closes it (quotes, triple quotes, backticks, Rust raw strings `r#"…"#`, C# verbatim, C++ raw), `marked.rs` the literals a mark opens (Elixir sigils, Ruby percent literals, whose brackets nest: `Delimited::step_closes`; one that interpolates before a delimiter that does not nest is left as code) and the quotes that open none (`$'`, a shell's `\'`), `regex.rs` regular expressions (JavaScript, Ruby) and where a value may start in each (`ValueStart`: after an operator or a word, and in Ruby as the argument of a call without parentheses), which the line counter reads too, `heredoc.rs` heredocs (`State::InHeredoc`, from the line after the marker to the terminator). `strings.rs` steps inside one (`StringKind::Delimited`, `StringKind::Template` with its `${…}` frames)
  - Only `"` opens a string unless `single_quote_strings` is set; elsewhere `'` opens a character literal, or is the quote of a Rust lifetime or label (`literals::character_len`); after an operand it is a prime in Haskell, OCaml, F# and Julia, and in Clojure it quotes a form (`Syntax::apostrophe`)
  - A quoted string ends with its line unless the language lets it span lines (`quotes_span_lines`) or the line ends with `\`; triple-quoted, raw and template literals persist
  - Block comments track nesting depth when `nested_block_comments` is true. A language may have a second kind (`other_block_comment`, Pascal's `(* *)` besides `{ }`); each is closed only by its own delimiter
  - `column_one_comments` (Fortran's fixed form: `C`, `c`, `*`) make a comment of the whole line; `directives` (`$omp`, `$acc`, `$ `) right after a comment marker make it code
  - `backslash_escapes` is false in Fortran and Pascal, where `'\'` is a one-character string
  - Pragmas (Haskell `{-# ... #-}`) are checked before block comments and counted as code
  - Shebang lines (`#!`) are always counted as code
  - `line_comment_not_before` field prevents `-->` from matching `--` in Haskell, and `#[` from matching `#` in Kaikai
  - `doc_attribute` delimiters (Kaikai `#[doc(` … `)]`) classify the whole attribute as comment; the state tracks the enclosed string literal so a `)]` inside the doc text does not close it early
  - `triple_quote_comments` (Python, `tqc: true`): a triple-quoted string is `InDocString`, comment unless code shares its line, as cloc counts docstrings
  - `detect_file` refines `detect` by content: a `.h` holding C++ (`namespace`, `template`, `class`, `std::`, ...) is C++

### Module structure: `src/loc/`

The `km loc` command, over `lang/`.

- **`report.rs`** — Formats results as a table sorted by code lines descending, with totals. Languages that tie go by name, as in `km report`, and authors by identity, as in `km authors` (`sort_languages`, `sort_authors`): the counts come out of hash maps, whose order changes from run to run.

- **`mod.rs`** — Orchestrates: walks directory tree (via `ignore` crate, respects `.gitignore`), detects language, deduplicates files by content hash (streaming), counts lines, aggregates by language.

### Shared: `src/walk.rs`

`source_files` is every recognized file (language by `detect_file`) of the kinds `--kind` reads; with tests excluded it also leaves out `EXAMPLE_DIRS` (examples, benchmarks) and the Rust modules declared under `#[cfg(test)]` (`test_blocks::rust_test_modules`). `code_files` is what metrics of code read: the kinds `kind::Selection::measures` keeps (code, and infrastructure in a language of code unless `[kinds] separate`) and no generated files (`util::is_generated_file`, by name, header marker or source map). `collect_analysis`, `score`, `report`, `dups`, `init`, `hotspots` and `churn` use it; `loc` and `deps` read `source_files`; `tc` filters history paths with `is_code_path`. The walk stops at a directory below the root that holds `.git` (a submodule, or a clone or worktree nested in the tree) when the walk lies in a repository or a directory between the root and it holds `.git` (`walk/nested.rs`, `Root`), unless the filter reads submodules (`ExcludeFilter::with_submodules`, from `--submodules` and `[walk] submodules`); `nested_repositories` names them, `leaving_out` drops on both sides what a ref could not write, and `reaches` tells whether the walk goes as far as a path a command finds on its own (the `go.mod` files of `deps`). `.gitignore`, `.git/info/exclude` and the global excludes file apply unless the filter reads what they match (`with_gitignore`, from `--no-gitignore` and `[walk] gitignore`).

### Shared: `src/at_ref.rs`

`RefTree::write` writes the tree of a ref to a temporary directory for `--trend`, `km score diff` and the gates of `km dups` against a ref (`--fail-on-increase`, `--fail-on-more-duplicated-lines`), with its submodules under the analysed path when the filter reads them, and gives the filter both sides are walked with: the command's, leaving out the repositories the working tree stops at and the submodules the ref could not read (warning for each, and whether it is left out on both sides or at the ref only). The temporary directory is marked as a repository, and each submodule written into it as one of its own: a `.git` holding the repository's `info/exclude`, so the ignore crate applies there the rules it applies in the working tree.

### Adding a new language

Use the `lang!` macro in `lang/language.rs`. For most languages:
```rust
lang!("LangName", ext: ["ext1", "ext2"],
      line: "//", block: "/*", "*/", sq: true,
      shebangs: ["interpreter"]),
```

Optional flags: `nested: true`, `sq: true` (single-quote strings), `tq: true` (triple-quote strings), `tqc: true` (triple-quoted strings count as comment, line-comment variant), `pragma: "{-#", "#-}"`. Use `lines: ["marker1", "marker2"]` for multiple line comment markers. For languages needing `line_comment_not_before`, `doc_attribute`, `raw_strings`, `other_block_comment`, `column_one_comments`, `directives`, `case_insensitive` or no `backslash_escapes`, write the `LanguageSpec` struct directly (see Rust, Haskell, Kaikai, Fortran and Pascal).

## Conventions

- The tool's output should match `cloc` as closely as possible — use `cloc` as the reference when validating changes. Where cloc misreads, kimun parts from it on purpose and the README says so: a comment marker inside a string (`"crates/*"`) opens no comment, while cloc takes it for one.
- Always run `cargo fmt` before `cargo clippy`. Then validate with `cargo clippy` (zero warnings required) and `cargo test` before considering a change complete.
- When adding or modifying a feature (new command, new flag, changed behavior), update `README.md` to reflect the change before considering the work done.
- `LEEME.md` is the Spanish edition of `README.md`, section by section. A change to one goes into the other.
- Tests in `lang/counter.rs` use `count_reader(Cursor::new(...))` to test the FSM without touching the filesystem.
- Tests in `loc/mod.rs` use `tempfile::tempdir()` for integration tests with real files.
- Tests exist in all modules: `counter.rs`, `language.rs`, `report.rs`, `mod.rs`.
- Edition 2024 Rust, at the version `rust-toolchain.toml` pins; Dependabot proposes the upgrades.

### Module structure: `src/mi/`

Maintainability Index (Visual Studio variant, 0–100 scale). Invoked via `km mi`.

- **`analyzer.rs`** — `MILevel` enum (Green/Yellow/Red), `MIMetrics` struct, `compute_mi()` with VS formula: `MAX(0, raw * 100/171)`.
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: walks files, calls `hal::analyze_file` and `cycom::analyze_file` (pub(crate)) for volume and complexity, classifies lines for LOC.

### Module structure: `src/miv/`

Maintainability Index (verifysoft variant with comment weight). Invoked via `km miv`.

- **`analyzer.rs`** — `MILevel` enum (Good/Moderate/Difficult), `MIMetrics` struct, `compute_mi()` function implementing the verifysoft formula with radians conversion for comment percentage.
- **`report.rs`** — Table and JSON output formatters (`FileMIMetrics`, `print_report`, `print_json`).
- **`mod.rs`** — Orchestration: walks files, calls `hal::analyze_file` and `cycom::analyze_file` (pub(crate)) for Halstead volume and cyclomatic complexity, classifies lines for LOC/comment counts, computes MI. Note: each file is read three times (once per analyzer) due to per-module architecture.

### Module structure: `src/cogcom/`

Cognitive complexity (SonarSource method). Invoked via `km cogcom`.

- **`analyzer.rs`** — Core computation: penalizes nesting increments and non-linear control structures. Brace-scoped code is read token by token along each line (`line_tokens`: keywords and braces in order), through `BraceScan`: a control keyword leaves its block pending until the next `{`, on its line or the next (Allman), and only that first brace nests, so closure/struct braces on the same line are not double-counted.
- **`detection.rs`** — Language-aware function boundary detection.
- **`markers.rs`** — Per-language complexity markers (keywords that trigger nesting increments, whether a ternary counts, whether keywords may name keys or symbols, the arrows that open a lambda's block).
- **`booleans.rs`** — Sequences of boolean operators, carried through parentheses and onto the next line when an operator sits at the edge two lines share. A Rust `||` that heads a closure is none (`detection::closures`, which `cycom` reads too).
- **`indented.rs`** — Indent-scoped code: the nesting of a line is the blocks around it that nest (not `try:`, `with`, `begin`, nor a line inside open brackets), whatever the width of the indentation.
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: walks files, computes per-function and per-file scores, sorts/filters results.

### Module structure: `src/hotspots/`

Hotspot analysis (Tornhill, change frequency × complexity). Invoked via `km hotspots`.

- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: opens git repo, counts commits per file, computes complexity (indent, cyclomatic or cognitive; lines of text for a document, `metric_of`), multiplies for hotspot score. Each `FileHotspot` carries its `metric`; the table is labelled by the one the files share. Uses `util::parse_since` for `--since` flag.

### Module structure: `src/knowledge/`

Knowledge maps (Tornhill, code ownership via git blame). Invoked via `km knowledge`.

- **`analyzer.rs`** — `RiskLevel` enum (Critical/High/Medium/Low), `FileOwnership` struct, `compute_ownership()` function that calculates primary owner, concentration, and knowledge loss risk. `compute_bus_factor()` is the truck factor: a file's authors hold at least `AUTHOR_SHARE` (0.75) of its main author's lines, and the authors of the most lines leave first until more than the threshold of the code, weighed by lines, has no author; with `--since`, inactive authors have left before counting.
- **`report.rs`** — Table and JSON output formatters. `--summary` mode aggregates by author (files owned, lines, languages, worst risk) as an alternative to the per-file view.
- **`mod.rs`** — Orchestration: opens git repo, walks files (filtering generated files), runs `blame_file()` per file, computes ownership, sorts/filters results. Uses `util::parse_since` for `--since` flag. `--summary` flag switches to author-level aggregation.

### Module structure: `src/tc/`

Temporal coupling analysis (Tornhill, files that change together). Invoked via `km tc`.

- **`analyzer.rs`** — `CouplingLevel` enum (Strong/Moderate/Weak), `FileCoupling` struct, `compute_coupling()` function that pairs co-changing files, calculates strength = shared_commits / min(commits_a, commits_b), and classifies by threshold (0.5 strong, 0.3 moderate).
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: opens git repo, calls `GitRepo::coupling_history()` (`git/coupling.rs`: commits per file and co-changes over the same commits, skipping those over `--max-changeset` and reverts with the commit they undo), `eligible_files` (`min_degree`, under the path analyzed, still in the working tree, code (`read`; with `--across` every kind `Selection::across` takes, and only pairs whose kinds differ are kept), the path filters through `kept_by`), `compute_coupling()` (pairs sharing at least `--min-shared`), `sort_pairs` (ties by shared commits, then path), filters results. Uses `util::parse_since` for `--since` flag. No filesystem walk needed — works entirely from git data.

### Shared: `src/git/`

`GitRepo` wraps `git2::Repository`. `blame.rs` runs `git blame --line-porcelain -w -M -C HEAD` (with `.git-blame-ignore-revs` when present) and falls back to libgit2 when the program is missing or fails; `parse_porcelain` joins its lines into runs. The files of a command are blamed together (`blame_files_since`, `blame_hunks_of`): `git blame` runs for several at a time (`parallel::each`), and libgit2 takes one by one those it failed for. `set_blame_copies` (from `--no-copies` or `[blame] copies = false`, through `main::blame_copies`) drops the `-C`, most of the time of a blame: lines moved to another file are then of who moved them. Blame and the commit walk read authors through `.mailmap`, and `identity` (email without case, or the name when there is none) is how every command tells people apart. `mod.rs` holds history walks, blame and tree extraction; `frequencies.rs` counts the commits of each file following renames (a pure move is no change), for `churn`, `hotspots`, `age` and `map`. Blame orders authors by lines, then most recent line, then identity, so the owner of a file is the same on every run. A shallow clone is warned about once on stderr. `changeset.rs` holds what concerns a change set: `diff_stats_since` (ref → working tree), `diff_stats_between` (two refs), `patch_stats` (a patch in git format), all through one `stats_of`, plus `co_change_history` and the merge base they start from. `FileDiffStat` carries the lines touched on both sides, the text of the deleted and added lines (`removed`, `inserted`) and a probe of added lines, so `lines_in` picks the side that matches a text: a patch need not be applied where it is measured. `removed_in` places each deleted line in that same text: where it was, or after the change the line that took its place. `before.rs` puts back the text before a change from the text after it (`FileDiffStat::before`). `tree.rs` reads files from the tree of a commit without checking it out (`files_at`, `has_file_at`). `extract_tree_to_dir`, which writes the tree of a ref for `--trend`, `km score diff` and the gates of `km dups` against a ref (`--fail-on-increase`, `--fail-on-more-duplicated-lines`), writes a symbolic link as a checkout does (`core.symlinks`): not at all where it is a link, which `walk.rs` skips, else as the file holding its path. A gitlink is written only when submodules are read: the tree of its commit, from the submodule's checkout, or from `.git/modules/<name>` (a valid name from the ref's `.gitmodules`) for one moved or removed since, recursively; one it cannot read is returned with the advice of its warning. `changes_since_in_workdir` then lists the files a changed submodule changed. `submodule_fixture.rs` builds, for the tests of every module that reads a ref, a superproject with a submodule, with libgit2 alone.

### Shared: `src/projects/`

Projects of a repository and the dependencies between them, read from manifests. Independent of the ecosystem: each one contributes a reader that turns a manifest's text into a `Manifest` (name, raw dependencies, workspace table); discovery, resolution and reach are shared.

- **`mod.rs`** — The model: `Project`, `Edge`, `Scope`, `Manifest`, `DepTarget`, and `reader`, which maps a manifest file name to its reader.
- **`discover.rs`** — `ProjectGraph::from_manifests` builds the graph from `(path, text)` pairs, so the manifests can come from disk (`discover`) or from the tree of a commit. `discover` walks the repository (skipping `node_modules`, `vendor` and `.terraform` anywhere, and `deps`, `_build`, `target` unless under `src`, `lib` or `app`, where they are modules of the project), builds one `Project` per directory and resolves each `DepTarget` (`Path`, `Name` within the same ecosystem, `Workspace`). Workspace roots (`[workspace]`, `workspaces`, `pnpm-workspace.yaml`, `apps_path`, `[tool.uv.workspace]`) are registered before projects, because an npm manifest at one is not a project. Skips `testdata` and `fixtures` inside test directories.
- **`radius.rs`** — `owner` gives the nearest project above a file; `workspace_of` tells when a file is the manifest or lock file of a workspace root, which governs every project under it. `radius` is a reverse BFS: non-dev edges first, then dev edges as terminal reaches, so a shorter dev path never hides a shipping one.
- **`cargo.rs`** / **`npm.rs`** / **`mix.rs`** / **`gomod.rs`** / **`pyproject.rs`** / **`pubspec.rs`** / **`terraform.rs`** — Readers. `terraform.rs` reads every `.tf` file: a module is a directory, named after it (`project_name`), and the `source` of a `module` block that starts with `./` or `../` is a `Path` dependency; `terraform_modules` hands the same to `deps/terraform.rs`. `mix.rs` is lexical: strips comments, then picks out `{:name, ...}` tuples; a `path:` it cannot attribute is counted in `unread`. `pyproject.rs` reads requirements as names and gives a directory to those a source names (`[tool.uv.sources]`, a Poetry `path`); `Ecosystem::key` makes Python names compare whatever their case and separators. `pubspec.rs` reads YAML by lines and indentation: the names, and the `path` directly under one.

To add an ecosystem: write a reader `fn read(&str) -> Manifest`, add its file name to `reader` and a variant to `Ecosystem`.

### Module structure: `src/ai/`

`km ai`: tools and skill for LLMs. `executor.rs` maps a tool name to `km <subcommand> --format json`; `schema.rs` holds the tool schemas; `skill.rs` the installable skill text; `permissions.rs` the Claude Code permissions. A new command for LLMs is added in all four.

### Module structure: `src/impact/`

Impact of a change: projects reached, diffusion and logical radius. Invoked via `km impact` with `--since-ref <REF>` (optionally `--until-ref`), `--diff <FILE>` or `--pr <NUMBER>` (needs `gh`).

- **`analyzer.rs`** — Pure functions. `compute_diffusion()` counts files, directories, subsystems (top-level directories), lines, and the normalized Shannon entropy of the modified lines. `missing_co_changes()` finds the files that usually change with the changed ones; confidence is directional (`shared / commits of the changed file`), unlike the symmetric strength of `tc`. Several changed files predicting the same file are merged as `Trigger`s, strongest first.
- **`help.rs`** — The long help of the command, apart from `cli_help.rs`.
- **`source.rs`** — `DiffSource` (what was asked: refs, a patch, a pull request) and `Change` (the source resolved against the repository). A `Change` answers the four things every source must: the files changed, where the preceding history ends, where manifests are read from (`graph`), and where a file is looked up (`has_file`). Between two refs the last two read the tree of the second ref, not the working tree.
- **`pr.rs`** — Pull requests through the GitHub CLI, run as a program. `plan` is pure: given which commits are local it picks refs or the patch. With base and head local it compares them. A squash or rebase merge whose head was never fetched is measured from the patch GitHub serves against the tree of the merge commit (`Plan::Merged`): the base GitHub reports may be many merges behind, so base..merge would count other pull requests. Tests never call the real `gh`: the program name is a parameter, and a script stands in for it.
- **`inert.rs`** — Changed files that reach nothing: documentation, plus the globs of `[impact] inert` in `.kimun.toml` (read from the repository root). They neither change their project nor make the reach unknown.
- **`entry.rs`** — Files that are run rather than used: the conventional task, script, example and bench directories and what a Rust package runs (`src/main.rs`, `build.rs`), when no source file uses them, plus the globs of `[impact] entry_points`. A dependent that is one and has no test is listed apart, not warned about as unprotected.
- **`routes.rs`** — Tests that reach a file through the route it serves: each test asks the routers nearest to it, and counts as a test that refers to the module behind the route. A signal of protection only: the router is not made a dependent of what it routes.
- **`reading.rs`** — The sources of a change read into a graph: templates go to the file that renders them and Cargo manifests name the packages; neither is a file of the graph.
- **`role.rs`** — What each file is to the radius: `Source`, `Test` or `Other` (test support, scripts). A file that holds tests is a test when it sits among tests or is a `tests.rs` module, and has a test of its own when it is a source. A Python `tests.py` is a test and a `conftest.py` test support, wherever they sit.
- **`protection.rs`** — How tests protect a source file, in degrees: `Direct` (a test refers to it or sits at the same `place`), `Named` (a test carries its name, or that of its directory, a directory apart, and mirrors no source file itself), `Users` (a file that uses it has a test), `None`. Only `None` is reported as unprotected.
- **`structural.rs`** — Blast radius at source level. Each changed file is narrowed on its own (`Narrowing`); the radius always goes through the exposed dependents. Reads `deps::graph::FileGraph` backwards from the changed sources. `Role` separates sources, tests and the rest (test support, scripts). `Exposure` says whether a dependent calls a changed function, refers to the module, or calls elsewhere. Tests protect what they refer to and what sits at the same `place` in the layout. Measured for every language that has a graph (`is_measured`).
- **`narrowing.rs`** — `Narrowing`: per changed file, the functions affected (`deps::graph::Narrowed`, with the module attributes that brought them in) or the reason every use counts (`Unnarrowed`).
- **`origins.rs`** — The origins of the radius: each changed source with what the change comes to in it (`removed::told`), and the deleted sources.
- **`removed.rs`** — What a change removes: `functions_removed` (public names defined on the deleted lines that the file no longer defines; Elixir and Python) and `deleted_files` (each deleted file of a graphed language as it was, from `FileDiffStat.removed`; an Elixir file whose modules are defined elsewhere moved). `structural.rs` adds the deleted files to the graph as `Role::Other` origins, counts removed functions among the changed ones, and lists who still uses them (`Structural.removed`). **`removed_report.rs`** renders the summary line and the warning.
- **`function_reach.rs`** — The radius past distance 1 through functions: a file is reached when one of its public functions calls a reached function (`deps::Calls`, per Elixir file); a `whole` use, a module named without a call, a call outside functions or a file whose functions are not told counts whole. `--max-distance` cuts it (`Structural.cut_at`).
- **`structural_report.rs`** / **`structural_json.rs`** — The structural block as text and as JSON.
- **`documentation.rs`** — Documents left behind by a change (`stale`): one per document, by its strongest `Signal`: `Declared` (`covers:` in its front matter, `[docs] covers`), `Referenced` (a link or code span names a changed file, whole, by its end, or a directory of two names or more above it; `gone` when the change deleted or moved it), `CoChanged` (the documents `missing_co_changes` finds, which `mod.rs` takes out of the logical radius). Documents in the change, changelogs and `[docs] ignore` are left out. **`documentation_report.rs`** renders the block, its JSON and the CI annotations on the changed files; `--fail-on-stale-docs` fails on the first two signals.
- **`copies.rs`** — Copies of changed values: `edits` reads the groups of values a change modifies (runs of lines holding literals, from `FileDiffStat.removed` and `inserted`) as they were and are, leaving out the lines `classify_reader` takes for comments, which hold no values; `copies` finds groups elsewhere holding most of the old values and not the new ones, first those a comment says mirror the changed file; the `Index` of `copies_index.rs`, the edits by their old values, keeps it from reading for groups a file that holds too few of them, and from comparing a group with the edits it shares too few with. `values.rs` reads the literals of a line (strings, word sigils, atoms, numbers). **`copies_report.rs`** renders the block and its JSON. `mod.rs` reads the rest of the tree only when an edit is found.
- **`http.rs`** — The HTTP level (`--http`): routes a change removes or changes in a Phoenix router (`deps::routes::declared`, against the router before the change, `FileDiffStat::before`) or behind a controller action it narrows to, and the client calls of the whole tree that ask for each, matched by verb and the end of the path. **`http_clients.rs`** reads the client calls (Tesla, Req, Finch, HTTPoison, `fetch`, `axios`, `requests`, `httpx`) and normalizes their paths; **`http_report.rs`** renders the block and its JSON. **`lexical.rs`** reads the tree for this level and for `copies.rs`.
- **`projects.rs`** — Blast radius at project level: maps the diff to projects of `crate::projects::ProjectGraph`, computes the reach, and renders its block of the report and of the JSON. A changed workspace root reaches its members at distance 1 with scope `workspace`. `affected()` is the list `--affected` prints: every project when a changed file belongs to none. `--affected` skips the history walk (`print_affected` in `mod.rs`).
- **`report.rs`** — `render_report` builds the table as a `String` and `print_report` prints it, so tests assert on the text. JSON, short and terse formatters.
- **`mod.rs`** — Orchestration: `GitRepo::diff_stats_since` for the diff (merge base with the ref → working tree, deletions included), `GitRepo::co_change_history` for the history, which ends at the merge base so the commits of the diff are never evidence, and skips commits touching more than `--max-changeset` files (sweeping changes relate files by accident). Drops generated files (`util::is_generated`), files already in the diff and files that no longer exist. New files and files outside `--since` go to `without_history`. Test files are always included.

### Module structure: `src/churn/`

Code churn — pure change frequency per source file. Invoked via `km churn`.

- **`analyzer.rs`** — `ChurnLevel` enum (High/Medium/Low), `FileChurn` struct, rate computed as commits ÷ months from the file's first commit, or the start of the `--since` window, to now (minimum 1 month).
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: opens git repo, counts commits per file, computes rate, sorts/filters. Uses `util::parse_since` for `--since` flag.

### Module structure: `src/deps/`

Dependency graph (file-level coupling from imports, cycles via Tarjan SCC). Invoked via `km deps`.

- **`elixir.rs`** — Elixir, where dependencies are between modules. `parse` sets comments and literals aside, names nested modules by indentation, undoes `alias`, and returns every module referred to with the function called on it. `changed_functions` maps touched lines to the public functions affected, carrying a change to a private function to the public ones that call it. Outside functions, `alias`/`require` are neutral and a module attribute changes the functions that read it; anything else is `Err(line)`. `is_build_config` tells `mix.exs`, `.formatter.exs` and `config/*.exs`, which neither define nor use modules in the graph.
- **`elixir_directives.rs`** — `import`, `use` and `defimpl`. `import Foo, only: [...]` gives calls; an import without `only:` and a protocol implemented are `whole` (any function may be reached); `use` is kept as `Using` (module and option). `bare_calls` gives the calls without a module that the file does not define.
- **`elixir_calls.rs`** — `calls`: for each public function of an Elixir file, the `Module.function` calls it makes, directly or through the functions of its file it reaches; `Source::function_calls` hands them to `km impact`.
- **`elixir_using.rs`** — What a file takes from modules of the project without naming it: `complete` reads again each file that `use`s one, with the `Injection` of the function the `use` runs (`name` for `use Foo, :name`, else `__using__`) and of what it splices with `unquote(helper())`: aliases, imports, references. Then each whole `import` of a module of the project answers the bare calls that match its public functions. `graph.rs` calls it before resolving references; `Use.whole` keeps that an edge may reach any function, so `km impact` reads such a user as referring to the module when the calls seen are left alone.
- **`elixir_attributes.rs`** — Module attributes set outside functions: the lines each value spans (indented deeper, plus the closing line), the functions that read it directly or through another attribute, and the attributes the compiler reads (`@derive`, `@behaviour`, Ecto's `@primary_key`) or the routes of a router, which keep every use counting. `elixir_functions::changed_functions` asks it for every touched line outside functions.
- **`elixir_compile.rs`** — What a file needs at compile time (`CompileTime`): the modules it `use`s and the calls it makes, outside `quote` blocks, plus what its `use`s inject. `graph.rs` marks `EdgeKind::Compile` a `use` and a call to a public macro or guard of the file used (`macros`). `import` and `require` alone are no compile-time use.
- **`elixir_literals.rs`** — `code_only` blanks comments, strings, sigils and character literals, keeping lines and columns. The code a string interpolates (`#{...}`) stays: it runs like any other.
- **`heex.rs`** — HEEx templates. `code` keeps only the Elixir of a template (braces, EEx tags, components called as tags; `<.button` as the local call `button(`), so prose never reads as a module; `owners` tells the module that renders a template kept in a file of its own. `embedded` picks the `~H` ones out of a source. `elixir::parse_with` reads both kinds with the aliases of the file. `km impact` hands the templates over; `km deps` reads only the `~H` ones.
- **`phoenix.rs`** — What Phoenix relates by name alone: a controller uses the views named after it (`PageController` and `PageJSON`, `PageHTML`, `PageView`).
- **`routes.rs`** — Phoenix routes, lexically. `declared` gives each route with its verb, action and line (`resources` as its seven routes); `routes` reads a router: each `scope` adds its path and alias to what is inside, by indentation. `requests` reads the paths a test asks for, only from calls that make a request. `serves` matches the two segment by segment.
- **`rust.rs`** — Rust, read lexically: the `mod` declarations of a file (with `#[path]` and the inline modules around them), every path of `use` trees and of code, the names `use` brings in, the types `impl` blocks are for, and whether the file holds `#[test]`s.
- **`rust_crates.rs`** — The module tree of each crate, grown from its root files by `mod` declarations, and `uses`: each path made absolute from the module it is written in and led to the file of the deepest module it names. Library crates answer to their package name. A module may have several files (`mod imp;` under opposite `#[cfg]`s, each with its `#[path]`); a path goes on through a crate re-exported under a name (`pub extern crate x as y`, `pub use x as y`). `mod x;` is no edge; a type uses the files of its `impl` blocks.
- **`graph.rs`** — `FileGraph::build` builds the file graph from `(path, language, text)` sources, so they can come from disk or from a commit's tree. `Layout` carries what is known besides the sources: paths to look up, the Go modules, the Cargo packages, the import roots of Python projects, the Dart packages, the aliases and packages of JavaScript. Elixir references resolve through a module index (nearest file, then `Related`: what the projects declare); Python, Go, C/C++, Java, C# and Ruby are read apart (`Apart`: `python_uses`, `golang`, `c_family`, `java`, `csharp`, `ruby_files`); the rest go through `extract_imports` + `resolve_import`. `Use.calls` keeps the functions called. Each `Use` has an `EdgeKind`: `Compile` (Elixir, `elixir_compile`), `Load`, `Deferred` (a Python import in a function, `import()`) or `Type` (`import type`, `if TYPE_CHECKING:`); `analyzer::build_graph` leaves the last two out of cycles but counts them in fan-in/fan-out, and `km impact` follows them all, except that a test's `Type` import protects nothing. Readers return a `Found`: the uses, their kinds and the imports that look internal but resolve to no file (`FileGraph.unresolved`): a quoted include that is no system header, a relative specifier of a script or relative Python import, a Go import within a module of the repository, a Dart URI of the project.
- **`extractor.rs`** — `extract_imports` dispatches by language name and returns raw import strings: the specifiers of the import forms for JS/TS, the import paths of Go (`golang_source`). Elixir and Rust are read apart, over the whole graph. `is_supported` decides which languages enter the graph.
- **`python.rs`** — Python extraction and resolution. `extract` reads every `import` and `from … import`, on several lines too, outside docstrings; `from a.b import c` is kept as `a.b:c`, since `c` may be a submodule. `resolve` looks an absolute import up from each ancestor of the importer that is not a package, and from `src` under each; a relative one from the importer's package. Then come the roots `Layout.python_roots` holds for the nearest project: what its `pyproject.toml` declares, read by `projects::python_roots`.
- **`python_blocks.rs`** — Where a Python statement runs, by indentation: under `if TYPE_CHECKING:` (`Type`), in a function (`Deferred`) or on load. Lines that go on inside brackets change no block.
- **`python_names.rs`** — What a Python module offers, by lines and indentation: `defined` gives its top-level names (functions, classes, assignments), `changed` the ones a change to some lines affects, carrying it to the names that mention them (`Err(line)` for code that runs on import), and `taken` what a file reads on a module it imports. `python::read` keeps the name each import binds.
- **`python_uses.rs`** — The files a Python source imports, each with the names it takes there, as `module.name`: what fills `Use.calls` for Python.
- **`golang.rs`** — Go, where an import names a package and a package is a directory. `Packages` holds the files of each directory that a package offers (no `_test.go`) and the modules of the repository, by the path each `go.mod` declares; an import leads to every file directly inside the directory it names. No edges between the files of one package, nor from a file to its own package unless it is an external test.
- **`golang_source.rs`** — The package clause and the imports of a Go source, read from tokens so that comments and literals hold no imports.
- **`javascript.rs`** — JavaScript and TypeScript. `extract` reads the specifiers of the import forms only (`import`, `export … from`, `require()`, `import()`) through a coarse tokenizer that skips comments. `resolve` takes a relative specifier from the importer, any other through the `paths` and `baseUrl` of the nearest config, then through the packages of the repository by name; `file_at` tries extensions, the TypeScript source of a `.js` and `index` files.
- **`javascript_imports.rs`** — The import forms over the tokens of `javascript.rs`, each with its `EdgeKind`: type-only imports and re-exports, `import()` as deferred.
- **`javascript_config.rs`** — What `tsconfig.json`/`jsconfig.json` (JSON with comments, `extends` followed within the repository) and `package.json` (name and entry points) say about imports, as `Modules` in `Layout.javascript`.
- **`dart.rs`** — Dart: `directives` reads the URIs of `import`, `export` and `part` at the head of a source, over the tokens of `javascript.rs`; `resolve` takes a relative one from the importer and a `package:` one through `Layout.dart_packages` (the names the `pubspec.yaml` files declare). `part of` is no edge.
- **`c_family.rs`** — C and C++: `includes` reads `#include` outside comments; `Files` resolves each one beside the includer (quoted), then in the directories above and their `include`, then by path suffix when one file is nearest. A header's sources (same name beside it, or `include/` mirrored to `src/`) are `implied` uses: in `FileGraph::implied`, not in `edges`, so `km deps` shows no cycle they would make, while `km impact` follows them (`uses_of`).
- **`c_like.rs`** — The tokens of Java and C#, without comments and literals (text blocks, raw, verbatim and interpolated strings, characters). A leading byte order mark is skipped.
- **`c_like_reader.rs`** — `chain_at` reads a chain of names (`a.b.C`, `a.b.*`); `Reader` is the walk the Java and C# readers share over a `Cursor`: braces through `punct`, `top_level` outside every type, `name` anywhere, never from a word after a dot.
- **`types.rs`** — `Types`: the files that declare each type, by qualified name. `Scope` is what a file sees: namespaces whole, aliases, enclosing namespaces; `resolve` reads a chain of names (`models.User.find`) to the type it starts with, `holding` gives the outer type of a nested one or a member.
- **`java.rs`** — Java: `read` gives the package, the imports (single, static, on demand), the top-level types and every chain of names of a file (`c_like_reader::chain_at`); `Classes` resolves them through `Types`, keeping the nearest of several declarations of one type (`types::nearest_all`).
- **`csharp.rs`** — C#: `read` follows the braces as namespace, type or body frames; at namespace level it reads `using` (plain, `global`, `static`, aliases), `namespace` (block or file-scoped) and type declarations (`record struct`, `delegate` too), and every chain of names, an attribute also as `NameAttribute`. `Namespaces` resolves through `Types`: a file sees its namespaces and their parents, the global namespace, its usings and the `global using`s at or above its directory.
- **`csharp_extensions.rs`** — C# extension methods: `read` records the non-private ones a top-level type declares (`this` first parameter) with their arity, and every call after a dot with its argument count. A call uses the one file that declares a method of that name and arity in a namespace the file sees; when several do, it is ambiguous and adds no edge.
- **`ruby_literals.rs`** — The tokens of Ruby, line by line, each with the column of its first token: comments, `=begin`/`=end` and what follows `__END__` give none; a string, heredoc, `%` literal, regular expression or character is one `Str` token on the line it starts on, while the code a string interpolates is read as code. `/`, `%`, `?` and `<<` open a literal or are operators by what precedes them.
- **`ruby.rs`** — Ruby: `read` follows classes and modules by indentation and gives the requires (`require_relative`, `require`, `load`, `autoload`, paths built from `__dir__`/`__FILE__`), the constants defined (a module that only holds other definitions is a namespace; a constant assigned in one is a definition) and every constant referred to, with the namespaces it is looked up from.
- **`ruby_files.rs`** — `Files` resolves Ruby over the graph: requires by path (`require_relative`) or under `lib`, `test`, `spec` and `app/*`; constants through an index of definitions, always on, whole from the innermost namespace out. Several definitions: the file named after the constant (`underscore`), else the nearest when they share a directory, else ambiguous (counted in `FileGraph::ambiguous`). Core classes are skipped, and only tests see what tests define.
- **`terraform.rs`** — Terraform files, read only when `--kind infra` is chosen: a file that calls a local module uses every `.tf` file of its directory (`Modules`, by directory); a local source that leads to no module is unresolved.
- **`markdown.rs`** — Markdown documents, read only when `--kind docs` is chosen: each links to what `docs::links::Notes` resolves its links and wikilinks to; a broken link is unresolved.
- **`kaikai.rs`** — Kaikai extraction and resolution: `import a.b.c` names a file under a package root, found by trying each ancestor directory of the importer; a package directory (`kai.toml`) names the file of its name, or every file in it when it has none. Each file is a module and the files of a package import each other, so they have no edges besides their imports (unlike Go).
- **`edges.rs`** — The file-level edges, kept in `DepResult.edges` (sorted, with their `EdgeKind`); the JSON lists those that leave the files shown.
- **`matrix_tree.rs`** — The order of the matrix over `crate::file_tree::Tree`: `order(tree, uses)` sorts the children of each directory so that a sibling comes before those it uses, by the uses that load or compile: SCCs stay together, inside one by uses given minus taken, ties by name.
- **`matrix.rs`** — The dependency structure matrix: `Expand` (`--depth`, `--focus`) picks the directories shown expanded, `Matrix::build` the rows and the cells (files of the column using files of the row), each with its `Mark` (cycle, against the layering, type-only or deferred), and `inside` (`matrix_inside.rs`): the collapsed directories whose files use each other, which the text names with their `--focus` when no cell shows a use.
- **`matrix_json.rs`** — The matrix as JSON (`--matrix --format json`): rows, expanded groups, every cell with its mark and uses, and the cells above the diagonal.
- **`matrix_text.rs`** — The matrix as text: rows numbered and named, columns by number, `!` on cells of a cycle, colours on a terminal, and the cells above the diagonal with the uses behind each.
- **`matrix_html.rs`** — The matrix as a page of `crate::html`: the tree already ordered, the files and the edges (with whether each loads and is in a cycle) as embedded JSON, and the directories to open expanded; `matrix_html.js` expands, collapses and counts the cells again in the browser, `matrix_html.css` styles it.
- **`analyzer.rs`** — `resolve_import` maps a raw import to project files per language (JavaScript and TypeScript resolve through `javascript::resolve` in the graph, since they need the layout); `build_graph` computes fan-in, fan-out and cycles (`tarjan_scc`, iterative).
- **`report.rs`** — `render_report` builds the table as a `String` and `print_report` prints it, so tests assert on the text. JSON, short and terse formatters.
- **`mod.rs`** — Orchestration: walks files, leaves unsupported languages out of the graph and counts them, extracts and resolves imports. `run` hands the matrix to `matrix_output` (printed, refused wider than the terminal, given as JSON, or written with `--html`) or prints the table (`run_table`); `sort_entries` and `visible_entries` hold the `--sort-by` and `--cycles-only`/`--top` logic apart from printing.

### Shared: `src/html.rs`

Self-contained HTML pages: `render` puts a `Page` (title, styles, body, script) in the shared shell with `html/base.css` (theme tokens, light and dark) and its data as the JSON of `#data`; `script_json` writes that JSON so no `<` can close the element. No external assets.

### Shared: `src/options.rs`, `src/run.rs`, `src/cli.rs`

`options.rs` holds what every command takes from the command line: `OutputMode`, `CommonArgs`, `ExcludeArgs`, `GateScope` and `ERR_CI_FORMAT_ONLY`. A command with arguments of its own declares them in its module (`deps::DepsArgs`, `impact::ImpactArgs`, `docs::DocsCommands`, `infra::InfraCommands`). `cli.rs` is the clap tree on top of them all, and only `main.rs` uses it. `run.rs` runs a command (`run_command`, `maybe_list_excluded`) for `main.rs` and `on_kind.rs`.

### Shared: `src/parallel.rs`

`each` gives what a function returns for each of many items, in their order, worked on as many threads as the machine runs at once. The blame of `git/blame.rs` runs through it.

### Shared: `src/nearest.rs`

`shared_depth` and `nearest`: the one file of several deepest in the directories it shares with another, for the readers of `deps` and the links of `docs`.

### Shared: `src/report_helpers.rs`

Output conventions every command follows. `shown_count` gives how many entries an output lists: a table `--top` rows (`DEFAULT_TOP`), JSON every entry unless `--top` is given, summaries and CI annotations every entry; `total_label` says when a totals row covers more files than it shows; `output_results` hands a table every entry and how many to show. `set_path_base` (called by `run::run_command`) and `shown` print every path relative to the repository root, or to the analyzed directory outside one.

### Shared: `src/detection/`

Function detection for `cycom`, `cogcom`, `smells` and `init`. `code_lines` gives the code lines they read, without preprocessor directives and their `\` continuations in the C family. `mod.rs` walks brace-scoped code: a line is a declaration by marker, or by shape over the signature it spans (`shape::signature`, `shape::is_c_family_function`), unless it starts inside open parentheses (`shape::continuation_lines`) or is an annotation or attribute. `body.rs` reads the body by braces (`BodyScan`; braces of a type in the parameter list are not the body). `script.rs` holds what `FunctionSyntax::Script` (JavaScript, TypeScript) adds: functions bound to a name and regex literals. `indented.rs` reads indent-scoped bodies and leaves `quote` blocks out of them. `signature.rs` joins a signature over the lines it spans; `declarations.rs` tells the declarations that are no function with a body (types with parentheses, abstract members) and neutralises operator names (`operator==`); `names.rs` names a function; `closures.rs` tells a Rust `||` that heads a closure without parameters (where an operand would start) from the operator. `outside_functions` gives the code lines no body holds, measured as `<file>`.

### Shared: `src/code_text/`

`read` gives the code of each line as analyzers of code measure it: the file is read whole, by the rules of its language, and comments become spaces and literals spaces within their quotes, closed on the line they open. What a language writes is read from `lang/literals`, as `km loc` reads it; `cursor.rs` is the walk along a line. Rust lifetimes and labels are no character literals; a template literal keeps the code of its `${…}`.

### Shared: `src/string_mask.rs`

`multi_line_string_mask` marks the interior lines of triple-quoted strings (`starts_in_string_mask` also marks the line that closes one, for readers of statements such as `deps/python.rs`);
`demote_multi_line_strings` turns those lines into `LineKind::Blank` so the
analyzers that select `LineKind::Code` skip them. Used by `hal`, `cycom`,
`cogcom`, and `smells` — prose or data inside a multi-line literal must not
count as control flow. `loc` is deliberately left alone: those lines are still
code for line counting. `code_view` is what those analyzers read: code lines
through `code_text`, comment lines as written, and the lines inside a literal
that spans lines turned into blanks. Code of a language that ignores case comes in
lower case (`case_fold`), and one without backslash escapes without its
backslashes.

### Shared: `src/code_view.rs`

`CodeView` holds the lines of a file and reads their `code_view` the first
time a measure asks for it: `score`, `report` and `mi` hand one to the measures
of a file (`hal::analyze_view`, `cycom::analyze_view`, `cogcom::analyze_view`),
so the view is read once per file.

### Shared: `src/imports.rs`

`without_imports` turns the lines of import declarations (Go, Rust, Java, Kotlin, Python, JavaScript, TypeScript) into `LineKind::Blank`, read on `code_text` so one quoted in a literal stays code. `dups::normalize_content` applies it, so `dups`, `score`, `report` and `init` measure duplication alike; `WalkConfig.include_imports` (`--include-imports`) turns it off.

### Shared: `src/case_fold.rs`

Languages that ignore case (`LanguageSpec::case_insensitive`: Fortran, Pascal)
are read in lower case by every analyzer that goes through `code_view`. In
Fortran the end of a construct written apart is joined (`end if` reads
`endif`), so it never reads as the construct it closes. Lines keep their
length, so `name_at` gives back a function name as written: `cycom`, `cogcom`
and `smells` report names that way.

### Shared: `src/detection/unit_bodies.rs`

Functions closed by words, for `FunctionSyntax::Fortran` and
`FunctionSyntax::Pascal` (`detect_function_bodies` hands them
over). Fortran: program units to the `end` that closes them, contained units
included, interface blocks skipped. Pascal: routines of the implementation to
the `end` of their `begin` block, after their local routines; the `interface`
section, class types, `forward` and `external` have no body. Unindented
sections and routines bound what conditional compilation leaves unbalanced,
and headers repeated under it with the routine's own name are one routine.
`cogcom` reads Fortran nesting from constructs (`fortran_statement`), Pascal
nesting from indentation, two columns a level.

### Shared: `src/rust_literals.rs`

Blanks comments and character literals of Rust, keeping lines; a string keeps its quotes and its content is handed apart, for `#[path = "…"]`. Read by `test_blocks` and `deps/rust.rs`.

### Shared: `src/test_blocks.rs`

`test_block_mask` marks the lines of each item under `#[cfg(test)]` of a Rust
file, attribute included: to where its braces balance, or to its `;` or `,`
when it has none. Comments and literals are read apart
(`rust_literals`). `without_test_blocks` turns those lines into
`LineKind::Blank`, and `production_kinds` does so for a Rust file when tests
are excluded. `util::read_and_classify` applies it, so every analyzer that
reads through it measures production code; the code after a test module is
still measured. `loc` and the line counts of `report` keep those lines.

### Module structure: `src/smells/`

Code smell detection. Invoked via `km smells`.

- **`rules.rs`** — Long functions and TODO debt.
- **`params.rs`** — Long parameter lists: the list after the function's name, top-level commas only.
- **`magic.rs`** — Magic numbers (note: `'_'` is a valid digit separator, included in `is_numeric_char`). `Declarations` follows a declaration across the data it opens (enum members, Go `const (`, tables, `type` unions); named keys and parameter defaults name their value.
- **`commented.rs`** — Commented-out code, outside documentation comments (`documentation_lines`).
- **`analyzer.rs`** — Per-file smell aggregation.
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: walks files (or a specific `--files` list), supports `--since-ref <REF>` to limit analysis to files changed since a git ref (ideal for CI/PR checks).

### Module structure: `src/age/`

File age classification. Invoked via `km age`.

- **`analyzer.rs`** — Classifies files as Active/Stale/Frozen based on days since last git commit. Thresholds configurable via `--active-days` and `--frozen-days`.
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: opens git repo, resolves last-commit date per file, classifies, sorts/filters.

### Module structure: `src/authors/`

Per-author ownership summary. Invoked via `km authors`.

- **`analyzer.rs`** — Aggregates `git blame` data across all files to produce per-author totals: files owned, lines, languages; `set_last_commits` dates each author by their last commit (`GitRepo::last_commit_times`).
- **`report.rs`** — Table and JSON output formatters.
- **`mod.rs`** — Orchestration: opens git repo, runs blame per file, aggregates by author. Uses `util::parse_since` for `--since` flag.

### Module structure: `src/report/`

Comprehensive multi-metric report. Invoked via `km report`.

- **`data.rs`** / **`builder.rs`** — Data types and per-file metric collection (LOC, dups, indent, Halstead, cyclomatic, MI).
- **`markdown.rs`** — Human-readable table report.
- **`json.rs`** — JSON output formatter.
- **`mod.rs`** — Orchestration: walks files once, runs all analyzers, emits unified report.

### Module structure: `src/map/`

Enclosure diagram of the code (Tornhill): directories as circles holding their files, a file's area by its code lines, coloured by a metric. Invoked via `km map --html FILE` or `--format json`.

- **`metric.rs`** — `ColorBy` (`score`, `hotspots`, `churn`, `age`, `knowledge`, `cycles`, `llm` with the thresholds of `[map]`) and the `Shade` of each file: a heat from -1 (red) through 0 (grey) to 1 (green) and the text shown on hover, keyed by the path under the analysed directory. Reads `hotspots::collect`, `churn`/`age` classifiers over `GitRepo`, `knowledge::collect` and `deps::analyze`.
- **`pack.rs`** — Circle packing as `d3.pack`: siblings placed on a front chain (Wang et al.); **`enclose.rs`** the smallest enclosing circle (Welzl, shuffled with a fixed seed).
- **`layout.rs`** — The `file_tree::Tree` of the files laid out: children packed largest first, then by name, the root `SIZE` across; every node after its parent.
- **`callout.rs`** — The share of the lines on each side of the scale, and the directory where each side gathers (many such lines, a large share of the directory, a part of the code rather than nearly all), labelled with the `Words` of the metric.
- **`page.rs`** — The page of `crate::html`, with `map.js` (SVG, zoom by view box, tooltip, legend), `map_callouts.js` (the labels), `map_patterns.js` (lines and dots that tell the sides apart without colour) and `map.css`.
- **`mod.rs`** — Orchestration: scores the files once (`score::measure`/`snapshot_of`) for their lines and the `score` colour, adds the shades, lays out and writes the page or the JSON.

### Shared: `src/kind.rs`

What each file is for: `Kind` (`Code`, `Docs`, `Infra`, `Data`), by language and path, and for YAML by its first lines (Kubernetes, CloudFormation, Ansible). `Selection` carries `--kind`, `[kinds] separate` and the globs `[kinds]` declares (`chose` tells whether `--kind` names a kind); it travels inside `walk::ExcludeFilter`, so every command reads it. `measures` decides what metrics of code read (without `--kind`, what they always read), `reads` what `loc` and `deps` read, `measures_path` the same for paths of history, and `kind_of_path` their kind.

### Module structure: `src/docs/`

Measures of documentation, the files of kind `docs`. `km docs refs`, `km docs links`, `km docs stale` and `km docs context` read Markdown documents whatever `--kind` says (`dispatch`, `main::on_kind`).

- **`markdown.rs`** — `scan` reads a document by paragraphs (`Block`: code spans and link texts go on across lines, each character keeps its line), skipping front matter, fenced and indented code and HTML comments. It gives the `Reference`s (links, images, reference definitions, `href`/`src`, code spans) and the anchors: headings named as GitHub names them (`slug`, `-1` for a repeated one) and `id`/`name` of HTML elements.
- **`refs.rs`** — `check` finds the dead references of a document against a `Repository`: the working tree (ignored files left out) with every trailing part of its paths, so `deps/graph.rs` names `src/deps/graph.rs`. A link is dead when its file or its heading is missing; an absolute link without extension is a route of a site and is not checked. A code span shaped like a path is dead when the history held it (`GitRepo::paths_in_history`, read only when a span names a path the tree lacks), or outside git when it starts at a name of the tree.
- **`report.rs`** — Table, JSON, one line, GitHub and CodeClimate annotations.
- **`links.rs`** — The links between documents: `links` gives the Markdown links and `[[wikilinks]]` (`Form::Note`) of a text; `Notes` resolves them by normalized path, or a wikilink by path from the root, else by note name without case or extension, the nearest of several (`nearest::nearest`). `Graph` holds the edges and broken links, fan-in and the groups (union-find); `is_entry_point` tells READMEs and indexes, which are no orphans. `deps/markdown.rs` uses `Notes` too, so `km deps --kind docs` reads the same graph (`Selection::chose`). **`links_report.rs`** prints `km docs links`.
- **`context.rs`** — `km docs context`: the `Role` of the files that steer agents (by name and path), approximate `tokens` (characters / 4), `rules` (lines of prose that ask), `repeated` lines across files (normalized, 30 characters or more). **`context_files.rs`** walks with `walk::walk` (no language needed), reads git through `commits_by_file`, leaves links to an already read file out of the repetition, and builds the repository-wide import catalog. **`imports.rs`** expands local Claude `@` mentions from `markdown/at_file.rs` within that catalog, once per load, up to four hops (following nested mentions only in Markdown). **`context_report.rs`** prints with `report_helpers::table`.
- **`agents.rs`** — `Agents`: what each coding agent reads (`files`, `select`, `max_bytes`), the built-in ones changed and extended by `[docs.agents]` (`config::AgentConfig`). `Agent::place` gives the directory a file counts for, by the longest name that matches, and its rank there. A new agent is an entry, not code.
- **`loads.rs`** — `loads`: per agent, for the analysed directory and each one under it that holds instructions, the `Guide`s from the repository root down, `tokens` of the files whole and `loaded_tokens` of what fits in the `Budget`, with the files `LeftOut` (`shadowed`, `truncated`, `over-budget`). A guide that could not be read still shadows. `expand` adds the imports of Claude.
- **`guides.rs`** — `guides_above` reads the instructions above an analysed subdirectory from a walk of its repository, which also fills the import catalog. **`context_gates.rs`** — `Gates`: `--max-tokens` (whole files), `--with-imports` and `--fail-on-truncated`.
- **`describes.rs`** — What a document describes, shared with `km impact`: `Rules` (`[docs] covers` and `ignore`, changelogs), the globs of `covers:` in a front matter (`declared_in`), and `names_of`/`names`: the path a reference names and whether it names a file, whole, by its end, or as a directory of two names or more above it.
- **`stale.rs`** — `km docs stale`: `Files` indexes the files of the tree by every end of their paths and by their directories; a document is behind when a file it covers or names has commits after its last one (`GitRepo::commits_by_file`, through `git log`). **`stale_report.rs`** prints it.
- **`mod.rs`** — Orchestration: the root of the repository, the documents of the walk, `--since-ref` (documents changed since the ref keep every dead reference, the rest only those that name a changed path, whole or by its end) and `--fail-on-dead`.

### Module structure: `src/infra/`

Measures of infrastructure code, the files of kind `infra`. `km infra smells` reads them whatever `--kind` says (`main::on_kind`, as `km docs` does). `commands.rs` holds its subcommands.

- **`crate::infra_lines`** (shared with `projects/terraform.rs`) — `Format` by language (`Hcl`, `Dockerfile`, `Yaml`, `Other`); `split` gives each line's code and comment (HCL `#`, `//`, `/* */`, heredocs as code; whole `#` lines in a Dockerfile; `#` outside quotes in YAML, where a quote opens only where a value starts). `assignments` reads `key: value`, `key = value`, `KEY=value` and `ENV`/`ARG`.
- **`secrets.rs`** — `names_secret` by the last word of a key (camel case and separators split), `is_literal` (variables, interpolations, references, tags, paths, numbers are not; an unquoted HCL value is an expression), `is_permission` (`id-token: write` or `read`, the permission of a workflow to ask for an OIDC token, holds none; the `id-token` of a kubeconfig is the token itself), `shaped`: known key prefixes and private keys.
- **`smells.rs`** — `Smell` (also the values of `--fail-on`) and `scan`: per line, the smells of assignments (secret, empty password, admin, image, action), shapes, `0.0.0.0/0`, `http://` to hosts that need TLS, MD5/SHA-1, suspicious comments, CI permissions; a Dockerfile adds unpinned `FROM` and a last `USER root`. One smell of each kind per line; `detail` is a `&'static str`, so nothing read from a file enters it.
- **`report.rs`** — Table (most severe first, through `report_helpers::table`), JSON in the shape of `km smells`, one line, GitHub and CodeClimate annotations by severity.
- **`mod.rs`** — Orchestration: the walk, `--since-ref` (`docs::changed_since`), `--fail-on`.

### Shared: `src/file_tree.rs`

Files as a tree of directories, rooted at the deepest directory holding every file, a directory holding only another merged with it. `deps/matrix_tree.rs` orders it for the dependency matrix; `map/layout.rs` packs it.

### Module structure: `src/score/`

Overall code health score (A++ to F--). Invoked via `km score`. Static metrics only (no git required); `--trend` and `km score diff` require a git repo.

- **`analyzer.rs`** — `Grade` enum (16 grades: A++ to F--), `Graded` (a score and its grade, which travel together), `DimensionScore`/`FileScore`/`ProjectScore` structs (a dimension holds `Option<Graded>`, `None` when no file of the target has its metric; a project, `None` when no dimension has a score, which is when there is nothing to grade: no code files, or no code line in them; `score_text`/`grade_text` show it as `-`), `score_to_grade()`, `Grade::numeric_rank()` (used for gate comparisons), `Grade::parse()` (for `--fail-below` CLI arg).
- **`report.rs`** — Table and JSON output formatters. Under the table, `dimension_note` names the dimensions without a score and says their weight went to the others (`unmeasured_note`).
- **`diff.rs`** — `ScoreDiff`/`DimensionDelta` types (`before`/`after` are `Option<Graded>`; `delta` is `None` when a side has nothing to grade) and `compute_diff()`. Asserts dimension count and names match before zipping to prevent silent model mismatches.
- **`diff_report.rs`** — Table and JSON formatters for diff output. The same note under the table (`dimension_notes`), once when both sides miss the same dimensions, else per side (`Before:`, `After:`).
- **`changed.rs`** — `--gate-scope changed`: pairs `GitRepo::changes_since_in_workdir` with per-file scores from both snapshots (keyed by path relative to the walked directory, displayed repo-relative), and fails when a file ending below the ref's project score dropped more than the tolerance (default 0.5, `GateScope::default_tolerance`), or when absolute duplicated lines grow. Files above that score, new files and deleted files never fail. With nothing graded at the ref (`baseline` is `None`) no file can fail on a drop, but growth of duplicated lines still fails.
- **`mod.rs`** — `ScoreGate` struct (`max_drop` from `--fail-if-worse` + `--gate-tolerance`, compared on unrounded scores; `scope` from `--gate-scope`; `fail_below`). `compute_snapshot()` keeps all per-file scores and duplicated lines for the changed-scope gate; `compute_score()` wraps it. `run()` for normal score. `run_diff()` for `--trend`/`km score diff`: writes the ref first and walks both snapshots with one filter, which leaves out the submodules the ref could not write; computes before/after snapshots, prints report, then evaluates quality gates (gates always evaluated after output so CI logs are complete). A gate with nothing to compare passes: `--fail-below` when there is nothing to grade now, the project drop gate when either side has nothing to grade, the changed-scope gate when there is nothing to grade now (with nothing graded at the ref it still compares duplicated lines); `skipped_gates()` builds the note saying so, which `run_diff` writes to stderr. `Measured::readable()` makes a target whose code files all fail to read an error, so a gate cannot pass on it; with at least one readable file it is a warning and the rest is graded.
- **`scoring.rs`** / **`collector.rs`** / **`normalize.rs`** — Dimension definitions, per-file metric extraction, and piecewise linear normalization curves (Halstead normalization uses effort per LOC). A metric that no file has gives its dimension no score (`weighted_mean` and `Effort::aggregate` return `None`); `compute_project_score()` is the weighted mean of the dimensions that have one, and a file's score leaves out the metrics it lacks the same way (`measured_mean`). With every dimension measured both are the weighted sums they always were. `collector::analyze_files` analyzes the code files, warning for and counting the ones that cannot be read. In a cognitive model the reading-effort dimension is an `Effort`: Halstead, or the Visual Studio MI for `ScoringModel::ExperimentalMi`.
- **`badge.rs`** — `--badge`: the score as a self-contained flat SVG (width estimated from the text, colour by the letter of the grade, grey and `not graded` when there is nothing to grade) or as the JSON of a shields.io endpoint badge, by the extension of the file.
- **`experimental.rs`** — `--experimental`: `measure` once with the experimental model, then `snapshot_of` it with both models, so the default score is printed beside the experimental one. A side with nothing to grade shows `-`, and no delta.
