## Unreleased

### Notes

- `km dups --fail-on-more-duplicated-lines REF` fails when there are more duplicated lines than at a git ref. `--fail-on-increase` compares the ratio, which rises when code without copies is removed and falls when a copy comes with enough new code.
- `km infra smells` quotes nothing of the files it reads, so that no detail can print a secret: `detail` is now a fixed text (`a secret key holds a literal`, `image has no tag`, `a URL over plain HTTP`, `TODO comment`). The name of the key, image, action or URL is no longer shown, and scripts that match on `detail` see the new text.

## v0.55.0 (2026-12-29)

### Notes

- `km docs context` shows how many tokens local imports (including non-Markdown files such as `@package.json`) add to each Claude load. `--max-tokens` checks direct loads by default; pass `--with-imports` to gate on estimated loads instead. It also fails if a direct instruction cannot be measured (including a symlink leaving the repository; links within the same repository keep being measured). JSON lists those files in `unmeasured`.
- `km docs context` now names the written import in `import_warnings` and `--with-imports` failures (reporting `unreadable` for binary or non-UTF-8 files and `too-large` past 1 MiB), and applies `--exclude` patterns to imported files outside an analysed subdirectory (matched relative to the repository root).
- `km docs context` reads what each agent loads from a table, which `[docs.agents]` in `.kimun.toml` changes or extends: its files, which of them wins in a directory and the bytes that fit. For `agents`, `AGENTS.override.md` now wins over `AGENTS.md` and 32 KiB are shared from the repository root down; JSON loads gain `loaded_tokens` and `left_out`, and `--fail-on-truncated` fails when a file is cut or left out by the budget. `tokens` and `--max-tokens` keep counting whole files.
- `km docs context` starts each load at the repository root, also when a subdirectory is analyzed: the guides above it now count, so `km docs context pkg/api --max-tokens N` can go over a limit it passed before. `.claude/CLAUDE.md` counts for the directory that holds `.claude` and no longer has a load of its own.

### Feat

- **docs**: each agent loads its files by its own precedence and budget
- **docs**: measure repo symlinks, non-Markdown imports and --with-imports
- **docs**: show what local Markdown imports add to a Claude load
- **dups**: leave import declarations out of duplicate detection

### Fix

- **score**: shorten paths at UTF-8 character boundaries
- **score**: use then_some to satisfy Rust 1.101 clippy
- **docs**: apply --exclude outside analysed subdirectories and name failing imports
- **impact**: a copy shares four values, or all of a smaller group
- **impact**: a group drops only the values deleted where it stands
- **tc, impact**: keep co-change history across file renames

### Refactor

- remove dead code, pass-through wrappers and repeated logic

## v0.54.0 (2026-12-20)

### Notes

- `km impact --format json` gives each changed file it cannot narrow a `cause` beside its `reason`: a code (`new_file`, `deleted`, `language`, `no_lines`, `outside`, `compile_time`, `unread`, `routes`) that stays the same when the words of `reason` change, so a tool need not match the sentence.
- `--trend`, `km score diff` and `km dups --fail-on-increase` read the ref with its `.gitignore`, as the working tree is read: a file tracked under an ignored path no longer moves them on a tree that did not change. `--no-gitignore`, or `gitignore = false` under `[walk]` in `.kimun.toml`, reads what `.gitignore` leaves out, on both sides, though untracked files it matches, such as build output, only the working tree has.
- `km knowledge`, `km authors` and `km loc --by-author` take `--no-copies`, and `.kimun.toml` takes `copies = false` under `[blame]`, which `km map --color-by knowledge` also reads: `git blame` then runs without `-C`, several times faster on a large repository, and lines moved from another file count for whoever moved them. The default and its output do not change.

### Feat

- **git**: --no-copies blames without following code between files
- **impact**: a file every use counts for names its cause as a code

### Fix

- **impact**: read the PR base commit from the REST API so --pr works with gh 2.45
- **walk**: a ref is read with its .gitignore, as the working tree is

### Refactor

- **impact**: the index of edits has a module of its own

### Perf

- **git**: the files of a command are blamed several at a time
- **impact**: a group is compared only with the edits it may copy
- **score**: the measures of a file share the view of its code
- **lang**: the classifier of lines runs over the bytes that open nothing

## v0.53.0 (2026-11-25)

### Notes

- Scores of Rust code go up a little where it uses closures without parameters (`x.unwrap_or_else(|| 0)`, `move || f()`). `km cogcom` no longer counts such a `||` as a boolean sequence nor `km cycom` as a decision, so cognitive and cyclomatic complexity go down.
- `km deps --matrix --format json` has a new field, `inside`: the collapsed directories whose files use each other.

### Feat

- **deps**: say where the uses are when the matrix shows none

### Fix

- **cogcom,cycom**: a Rust closure without parameters is no boolean operator

## v0.52.0 (2026-11-24)

### Notes

- Scores move for Clojure, Erlang, F#, Haskell, Julia, Nim, OCaml and R. They now have Halstead rules, so `km hal` and `km miv` measure them and the Halstead dimension of `km score` has data for them. Haskell type signatures are left out, as TypeScript's type declarations are.
- `km loc` reads a `'` after a name or a closing bracket as code in Haskell, OCaml, F# and Julia (`x'`, the adjoint `A'`), and every `'` as code in Clojure, where it quotes a form. It no longer opens a character literal there, so a few lines of these languages may count differently.

### Feat

- **hal**: Halstead rules for Clojure, Erlang, F#, Haskell, Julia, Nim, OCaml and R

### Refactor

- **hal**: one step per token, and type names shared between languages

## v0.51.0 (2026-11-24)

### Notes

- Scores move for repositories with initialized submodules. The walk stops at a submodule, and at any other repository nested in the tree, in the working tree and at a ref alike, so their code no longer counts, as in a checkout without them, and a submodule no longer moves `--trend` or `km dups --fail-on-increase` on a tree that did not change. `--submodules`, or `submodules = true` under `[walk]` in `.kimun.toml`, reads them on both sides.

### Fix

- **infra**: the id-token permission of a workflow holds no secret
- **infra**: a key after a multibyte character is read without a panic
- **walk**: submodules are left out unless --submodules reads them

## v0.50.0 (2026-11-22)

### Notes

- `km impact` reads no values from comments when it looks for copies of a changed value, so a comment that mentions the old values is no longer reported as a copy.

### Fix

- **impact**: a comment holds no values for the copies of a change

### Perf

- **impact**: a group too small to hold a copy is passed over

## v0.49.0 (2026-11-20)

### Notes

- File scores move. A dimension that no file of the target measures (Halstead for a file of imports or types alone) has no score, `-` in the table and `null` in JSON, and its weight is spread over the measured dimensions; a note under the table says which. A file's own score leaves out the metrics it lacks the same way, where it counted them as 50. A fully measured project keeps the score it had.
- Files without a code line leave nothing to grade, and a byte order mark is no longer read as code.
- `km loc` counts as 0.46.1 did where 0.47.0 and 0.48.0 lost code: after a quote in an Elixir doc, a regex, a sigil or a Ruby `%` literal. `km hal` reads the Python code after a triple-quoted string that spans lines again.
- `km score --trend` reads symbolic links at the ref as the working tree has them, so an unchanged tree no longer fails the gates.

### Fix

- **loc**: languages and authors that tie come in the same order
- **git**: a symbolic link at a ref is written as the checkout writes it
- **score**: no code lines leave nothing to grade, as no code files do
- **lang**: a byte order mark is no text of a source
- **score**: what was not measured is left out, not counted as 0 or 50
- **loc**: a quote in a regex, a sigil or a %-literal opens no string
- **hal**: the code after a Python string that spans lines is read
- **loc**: a quote in the text of an Elixir doc opens no string

## v0.48.0 (2026-11-17)

### Notes

- Lua, Perl, Scala and Zig have Halstead metrics: `km hal`, `km miv` and `km score` measure them. A project in one of them, which `km score` capped at B- (79.0) for lack of Halstead data, now gets the score its code earns.

### Feat

- **hal**: Halstead rules for Lua, Perl, Scala and Zig

### Refactor

- nothing above the diagonal of the module matrix of src/
- languages and line classifier out of loc/, Rust literals out of deps/

## v0.47.0 (2026-11-16)

### Notes

- Scores move. Cyclomatic and cognitive complexity now follow the same rules in every language, and comments and strings are read as each language writes them, so `km cycom`, `km cogcom`, `km loc` and `km score` give different numbers than 0.46 on the same code. Compare a project against itself measured with the same version.
- A target with nothing to grade has no grade: `-` in the table, short and terse formats, `null` for `score` and `grade` in JSON, where it was `F--` and `0.0`.
- The Linux binaries are linked against glibc 2.17, so they run on older distributions.

### Fix

- **score**: a target with nothing to grade gets no grade, not F--
- **cogcom**: follow the SonarSource rules the audit found missing
- **cycom**: the same construct counts the same in every language
- **loc**: strings read as each language writes them, across lines too
- **detection**: a type is never a function, and code outside functions is measured
- **git**: owners tie the same way on every run, and tc counts both sides alike
- **analyzers**: comments and literals read by the rules of each language
- **detection**: an indented function keeps its body after a signature on several lines

### Refactor

- **detection**: bracket balance and body test in functions of their own

## v0.46.1 (2026-11-04)

### Fix

- **impact**: a callee after a multibyte character is read without a panic

## v0.46.0 (2026-11-04)

### Feat

- **impact**: --http links changed routes to the client calls that ask for them
- **impact**: copies of changed values left behind outside the diff
- **impact**: removed functions and deleted files are origins of the radius
- **impact**: module attributes narrowed over every line of their value

### Refactor

- **impact**: the origins of the radius in a module of their own
- **impact**: the removal origins read and listed in removed.rs
- **impact**: attributes and narrowing in modules of their own

## v0.45.0 (2026-10-23)

### Fix

- **map**: colours that survive colour blindness, and optional patterns for print

### Refactor

- **map**: the patterns in a script of their own

## v0.44.0 (2026-10-21)

### Feat

- **score**: --badge writes a badge of the score for a README

## v0.43.0 (2026-10-21)

### Feat

- **kaikai**: the operators and syntax of kaikai 0.170

## v0.42.0 (2026-10-21)

### Feat

- git commands over docs and infra, km tc --across
- Terraform modules as projects for km impact and km deps
- km infra smells, security smells of infrastructure code
- km docs context, the files that steer coding agents
- km docs links, the graph of notes

## v0.41.0 (2026-10-21)

### Feat

- km docs stale, documents behind the code they describe
- **impact**: documents left behind by a change
- km docs refs, dead references in documentation
- file kinds (code, docs, infra, data), chosen with --kind

## v0.40.0 (2026-10-20)

### Feat

- **config**: [exclude] in .kimun.toml leaves files and directories out of every command

## v0.39.0 (2026-10-19)

### Feat

- **impact**: the Elixir radius follows functions past distance 1, with --max-distance
- **html**: pages credit what they build on; Adam Tornhill's name spelled right
- **map**: callouts name the directory they mark
- **map**: --color-by llm, with the share of lines and labels where each side gathers

## v0.38.0 (2026-10-18)

### Feat

- **map**: enclosure diagram of the code, coloured by a metric
- **deps**: the dependency matrix as JSON
- **deps**: the dependency matrix as an interactive HTML page
- **deps**: dependency structure matrix as text, with --matrix, --depth and --focus

### Fix

- **walk**: files come by name on every system; pages share their shell

## v0.37.0 (2026-10-18)

### Feat

- **deps**: keep the file edges and list them in the JSON
- **deps**: Elixir uses needed to compile are compile edges
- **deps**: Ruby graph through requires and the constants named
- **deps**: imports that do not load leave cycles, unresolved internal imports are reported
- **deps**: Elixir use injects, import answers bare calls
- **deps**: C# extension methods reach their class; Kaikai package imports name one file
- **score**: the experimental MI counts each file once, on a gentler curve
- **score**: --experimental scores with the Maintainability Index in place of Halstead
- **deps**: C# graph through namespaces, usings and the types named
- **deps**: Java graph through packages, imports and the classes named
- **deps**: C and C++ include graph, with the sources behind each header
- **deps**: JS/TS imports resolve through tsconfig aliases and workspace packages
- **loc**: Fortran and Pascal, with complexity and Halstead

### Fix

- **deps**: the compile-time footer names what counts
- **deps**: Go imports come from code, Rust facades and cfg alternatives are followed, mix.exs leaves the module graph
- **output**: totals cover every file, JSON lists every entry, one form for paths
- **blame**: reformats and moved code keep their author, Last Active is the last commit
- **history**: tc pairs only real coupling, churn rate over a common window, knowledge risk needs a window
- **smells**: documentation is not commented-out code, named values are not magic, parameters after the name
- **loc**: Python docstrings are comment, C++ headers, and rst, yacc, lex, EEx, CMake, jq
- **metrics**: dups counts each duplicated line once, Halstead skips TypeScript types
- **complexity**: cogcom reads every keyword of a line, Elixir branches count
- **detection**: signatures over several lines, continuations, annotations, Script and Elixir macros
- **walk**: metrics of code leave out generated files, data, prose, examples and test modules
- **knowledge**: the bus factor counts who would have to leave, not who covers 80%

### Refactor

- indent structure in a module of its own, smaller walk functions
- **knowledge**: split the bus factor and its report into smaller functions

## v0.36.0 (2026-10-16)

### Feat

- **hal**: Elixir has Halstead rules, and its doc heredocs count as comments
- **score**: file size weighs 10%, and --model cogcom-0.35 keeps the former weights

### Fix

- **loc**: JSX and TSX files are recognised
- **test**: the program that stands in for gh is no longer written by the tests

### Refactor

- **impact**: the radius is measured for every language that has a graph

## v0.35.0 (2026-10-12)

### Feat

- leave inline Rust tests out of every metric
- **deps**: a Go import leads to every file of the package it names

### Fix

- **loc**: read the raw strings of Rust
- **install**: km builds without the OpenSSL headers of the system

## v0.34.3 (2026-10-12)

### Fix

- **dups**: only the item under `#[cfg(test)]` is left out, not the rest of the file
- **detection**: Rust lifetimes, items and bodiless declarations are not taken for functions

## v0.34.2 (2026-10-12)

### Build

- **deps**: update the dependencies, git2 0.21, reqwest 0.13 and toml 1.1 among them

## v0.34.1 (2026-10-11)

### Fix

- **cogcom**: a function body introduced by `=` ends at its indentation

### Refactor

- **detection**: one walk for brace and indent scoped functions

## v0.34.0 (2026-10-09)

### Feat

- **projects**: the development groups of PDM are dev dependencies

## v0.33.0 (2026-10-09)

### Feat

- **impact**: a Python change is narrowed to the names it touches
- **deps**: Python imports follow the roots a pyproject.toml declares
- **projects**: pyproject.toml is a manifest
- **deps**: Python imports, absolute and relative, resolve to the files they name

### Refactor

- **deps**: what a Python file uses is read in a module of its own

## v0.32.0 (2026-10-08)

### Feat

- **deps**: the Rust graph is what files use, not the module tree

### Fix

- **impact**: what a Rust package runs is an entry point, and vendor stays out

## v0.31.2 (2026-10-08)

### Fix

- **deps**: the code an Elixir string interpolates is code

## v0.31.1 (2026-10-08)

### Fix

- **impact**: a test line with text beyond ASCII before a call no longer stops the measure
- **impact**: a mirrored test names no other file, and a run-time segment matches only a parameter

## v0.31.0 (2026-10-07)

### Feat

- **impact**: a test that requests a route protects the module that serves it

### Fix

- **impact**: see what the web layer uses by convention, and tell entry points apart

## v0.30.1 (2026-10-07)

### Fix

- **impact**: start the radius from the files that call what changed

## v0.30.0 (2026-10-06)

### Feat

- **impact**: tell how a file is protected, not only whether a test names it

### Fix

- **impact**: measure a merged pull request from its patch, not from its base

## v0.29.0 (2026-10-06)

### Feat

- **impact**: narrow each changed file on its own, and make --affected usable

## v0.28.0 (2026-10-05)

### Feat

- **impact**: blast radius at source level, with Elixir narrowed to functions

## v0.27.0 (2026-10-05)

### Feat

- **impact**: measure a branch, a patch or a pull request
- **impact**: blast radius at project level, from manifests
- **impact**: add km impact with diffusion and co-change of a diff

### Refactor

- **git**: move the change set code to its own file

## v0.26.2 (2026-10-04)

### Fix

- **deps**: read `pub(in path) mod` declarations in Rust files

### Refactor

- **deps**: take sorting, selection and table rendering out of the printing path

## v0.26.1 (2026-10-04)

### Fix

- **deps**: read Kaikai imports and stop reporting unsupported languages as zero
  - `km deps` now reads Kaikai imports (`import a.b.c`, `import a.b as x`, `import a.b.{f, g}`), so `.kai` files report real fan-in, fan-out and cycles instead of zeros. An `import` inside a comment, a string or a `#[doc("""...""")]` block is ignored.
  - `import a.b.c` resolves to `a/b/c.kai` under each ancestor directory of the importing file, nearest first. A directory with a `kai.toml` is a package: importing it depends on the `.kai` files directly inside it. An import that resolves to no analysed file is external.
  - Files in a language `km deps` does not support are left out of the graph instead of being listed with zero dependencies. The table footer, an `unsupported` array in the JSON and `unsupported:N` in the `short` format say how many were skipped. The JSON `files` array and the `short` format's `files:N` no longer count them.

### Refactor

- **deps**: move Kaikai extraction and resolution into their own module

## v0.26.0 (2026-09-24)

### Feat

- **score**: add --gate-scope changed to gate on the files a diff touches
  - `km score --trend REF --fail-if-worse --gate-scope changed` looks only at the files the diff touches. It fails when a modified or renamed file ends below the project score at `REF` after dropping more than `--gate-tolerance`, or when the project's duplicated lines grow.
  - Files above the project score, new files and deleted files never fail it, so deleting healthy code no longer fails the gate.
  - The report and JSON list every changed file with its before/after score, and the error names each file responsible.
  - The default scope stays `project` (the aggregate score), so existing pipelines are unchanged.
- **score**: add --gate-tolerance to set the drop --fail-if-worse allows
  - `--gate-tolerance POINTS` sets how many points the score may drop before `--fail-if-worse` fails. Defaults: `0.01` with `--gate-scope project`, `0.5` with `--gate-scope changed`.

### Fix

- **score**: gate on unrounded scores and show the overall at two decimals
  - `--fail-if-worse` rounded scores before comparing, so a drop under 0.01 could fail when it crossed a rounding boundary. It now compares the unrounded scores.
  - The `--trend` report (table, `short` and `terse`) now shows the overall score with two decimals. The gate error shows the drop with four decimals and names the tolerance.

## v0.25.1 (2026-09-23)

### Fix

- filter --per-function rows by --min-complexity
- **kaikai**: treat #[doc] as comment and skip multi-line string interiors

### Refactor

- **loc**: factor out string scanning and collapse the lang_spec arms

## v0.25.0 (2026-08-14)

### Feat

- **shell**: decompose Bourne/Bash/Zsh files into per-function metrics

### Fix

- **smells**: match debt markers as whole words; keep BUG case-sensitive
- **smells**: don't flag magic numbers in shell constant declarations

## v0.24.0 (2026-06-04)

### Feat

- **smells**: break down per-file table by smell type
- add km init to generate calibrated .kimun.toml

### Fix

- don't fail score gate on sub-0.01 rounding-noise regression
- don't treat function-like #define macros as functions

## v0.23.0 (2026-05-28)

### Feat

- add Kaikai complexity and Halstead metrics support

### Fix

- link advapi32 on Windows for libgit2-sys

## v0.22.0 (2026-05-28)

### Feat

- add Kaikai language support (.kai)

## v0.21.0 (2026-04-19)

### BREAKING CHANGE

- `--json` flag removed. Use `--format json` instead.
The per-command `--format` option on cycom/cogcom/smells is replaced by
the common `--format` flag (e.g. `--format github` for CI annotations).

### Feat

- add project-level configuration via .kimun.toml
- add --format codeclimate (alias --format gitlab) for GitLab Code Quality (#31)
- consolidate --json/--short/--terse into --format flag

### Fix

- replace sort_by with sort_by_key (clippy::unnecessary_sort_by) (#32)
- **score**: address review issues in quality gate format tests
- **score**: use two decimal places in quality gate failure message
- address code review findings from --format consolidation

### Refactor

- **main**: extract complex match arms to dedicated dispatch functions

## v0.20.0 (2026-04-05)

### Feat

- **dups**: add --fail-on-increase gate to prevent duplication debt growth
- **knowledge**: add --bus-factor flag to km knowledge
- **knowledge**: add --author flag to filter files by primary owner

### Refactor

- reduce cognitive complexity to recover A- score

## v0.19.0 (2026-04-05)

### Feat

- add km deps — dependency graph analysis with cycle detection
- add shell completion support via km completions <shell>
- add --format github|json to cycom, cogcom, and smells
- **score**: add --fail-if-worse and --fail-below gates to --trend

## v0.18.0 (2026-04-05)

### Feat

- **dups**: add --max-duplicates and --max-dup-ratio CI quality gates
- **churn**: add km churn command for pure change-frequency analysis
- **score**: add --trend flag to compare score against a git ref
- **knowledge**: add --summary flag for per-author ownership aggregation
- **smells**: add --files and --since-ref for PR-scoped analysis

### Fix

- three bugs found in post-merge quality review
- **report**: unify Unicode-safe column widths across all report formatters

## v0.17.0 (2026-04-04)

### Feat

- **loc**: add --by-author flag to break down lines by git author
- add `km smells` command for code smell detection
- add km authors command for per-author ownership summary
- **age**: add km age command to classify files by last git modification
- **ai**: add permissions command and --with-permissions flag for skill install

### Fix

- **loc**: fix table alignment and replace magic numbers with named constants

### Refactor

- extract print_per_function_breakdown to report_helpers

## v0.16.0 (2026-04-02)

### Feat

- **loc**: add HTML EEx (.heex) and PO File (.po, .pot) language support

## v0.15.1 (2026-03-03)

### Fix

- install project-level skill at git repo root, not cwd

### Feat

- add --exclude-ext, --exclude-dir, --exclude, --include-ext, and --list-excluded filters

### Refactor

- consolidate duplicated function detection into shared module
- extract `indent_level` to `util.rs`, remove 3 duplicates

## v0.14.0 (2026-03-01)

### Feat

- add `--model legacy` flag to `km score` for backward compatibility
- add cognitive complexity (SonarSource 2017), replace MI+cyclomatic in score
- add `km score diff` and auto-update homebrew on release

## v0.13.3 (2026-02-25)

## 0.12.3 (2026-02-19)

### Refactor

- improve code health score from C- to A (68→90)

## 0.12.2 (2026-02-18)

### Fix

- address nitpicks from code review

## 0.12.1 (2026-02-18)

### Fix

- address serious issues from second code review
- deduplicate files by content hash in km report (consistent with km loc)
- address blocking issues from second code review
- critical bugs found in code review

### Refactor

- address design issues from code review
- split large modules and add docs to reach A-
- improve test structure to move to B+

## 0.12.0 (2026-02-16)

### Feat

- install claude skill
- ai claude provider

### Fix

- dups now strips #[cfg(test)] blocks when excluding tests, matching score behavior

### Refactor

- read_and_classify and piecewise
- remove dups

## 0.11.0 (2026-02-16)

### Feat

- general score (grade)

## 0.10.0 (2026-02-16)

### Feat

- add version flag to show version
- add tc command (temporal coupling)

## 0.9.0 (2026-02-10)

### Feat

- add knowledge command (thornhill metric)

### Fix

- improve hotspots after code review

## 0.8.0 (2026-02-09)

### Feat

- add hotspots (tornhill)
- add git module with file frequency and temporal coupling APIs (git2)
- add --full flag to report command

### Refactor

- 1 pass to calculate mi and miv

## 0.7.0 (2026-02-09)

### Feat

- implement km report command
- full report

## 0.6.1 (2026-02-09)

### Refactor

- improve mi/miv sort stability, docs, and test coverage

## 0.6.0 (2026-02-09)

### Feat

- implements mi visual studio version
- implements maintainability index verisoft

## 0.5.0 (2026-02-09)

### Feat

- add hal command for Halstead complexity metrics

## 0.4.0 (2026-02-09)

### Feat

- add cycom command for cyclomatic complexity analysis

### Fix

- false positive for keywords inside block

### Refactor

- fix cycom false positives and split complex functions

## 0.3.0 (2026-02-08)

### Feat

- **indent**: use logical indentation levels and add complexity labels
- **indent**: add qualitative complexity labels based on indentation stddev
- add indent command for indentation complexity analysis

### Refactor

- shared code

## 0.2.0 (2026-02-07)

### Feat

- **dups**: add --include-tests flag
- **dups**: apply Rule of Three to classify duplicate severity
- **dups**: add --json flag to dups command for machine-readable output
- add --json flag to loc command for machine-readable output
- add dups command for duplicate code detection
- add --verbose/-v flag to loc command

### Fix

- include hidden files in directory walk and filter out .git directory

## 0.1.0 (2026-02-07)

### Feat

- loc command to count lines of code by programming language

### Fix

- improve count for perl, haskell, dos and bash
