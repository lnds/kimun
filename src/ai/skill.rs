/// AI provider skill installer.
///
/// Installs a Claude Code skill file (`SKILL.md`) that teaches the AI
/// provider how to invoke the `km` CLI for code analysis. The skill
/// can be installed at project level (`.claude/skills/`) or user level
/// (`~/.claude/skills/`). With `--with-permissions`, also configures
/// bash permissions so `km` commands run without prompting.
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

/// Skill markdown content embedded at compile time.
/// Describes all available `km` subcommands and their JSON schemas.
const SKILL_CONTENT: &str = r#"---
name: km-analyze
description: Analyze a code repository using km (code metrics) tool
---

# km — Code Metrics Analysis Skill

You have access to the `km` CLI tool for comprehensive code analysis. Use it to analyze repositories across multiple dimensions.

## Available Commands

Run these via the Bash tool. Always use `--format json` for machine-readable output.

### Lines of Code
```bash
km loc [PATH] --format json
```
Language breakdown: files, blank lines, comment lines, code lines.

### Code Health Score
```bash
km score [PATH] --format json
km score [PATH] --format json --model legacy
```
Overall grade (A++ to F--). Default model (cogcom): 5 dimensions — cognitive complexity, duplication, indentation, Halstead effort, file size. Legacy model (--model legacy): 6 dimensions — MI, cyclomatic complexity, duplication, indentation, Halstead effort, file size. `--model cogcom-0.35` keeps the weights up to v0.35, with file size at 15%.

### Score Diff (requires git)
```bash
km score diff [PATH] --format json --git-ref HEAD~1
```
Compare current code health score against a git ref. Shows per-dimension deltas.

### Cognitive Complexity
```bash
km cogcom [PATH] --format json --top 20
```
SonarSource method (2017). Measures how difficult code is to understand, penalizing deep nesting.

### Cyclomatic Complexity
```bash
km cycom [PATH] --format json --top 20
```
Per-file and per-function complexity. High values indicate hard-to-test code.

### Maintainability Index
```bash
km miv [PATH] --format json --top 20
```
Verifysoft variant (with comment weight). Values below 65 are hard to maintain.

### Halstead Complexity
```bash
km hal [PATH] --format json --top 20 --sort-by effort
```
Effort, volume, and estimated bugs per file.

### Indentation Complexity
```bash
km indent [PATH] --format json
```
Indentation depth stddev — high values suggest deeply nested code.

### Duplicate Code
```bash
km dups [PATH] --format json --report
```
Duplicate blocks across the project.

### Hotspots (requires git)
```bash
km hotspots [PATH] --format json --top 20
km hotspots [PATH] --format json --kind docs
```
Files that change frequently AND have high complexity — top refactoring targets. With `--kind docs`, documents measured by their lines: the long ones rewritten most often. `--kind` works on every command that reads git history.

### Code Ownership (requires git)
```bash
km knowledge [PATH] --format json --top 20
```
Bus factor risk per file via git blame analysis.

### Temporal Coupling (requires git)
```bash
km tc [PATH] --format json --top 20
km tc [PATH] --format json --across
```
Files that change together in commits — hidden dependencies. With `--across`, only pairs of different kinds: the documents and infrastructure that change with the code they describe or deploy.

### Blast Radius of a Change (requires git)
```bash
km impact [PATH] --format json --since-ref origin/main
km impact [PATH] --format json --pr 123
```
How far a change reaches before it is merged. `--since-ref` measures the current branch against a ref; `--pr` measures a GitHub pull request and needs the `gh` CLI. Read it in this order:
- `structural.direct`: source files that use what changed. `exposure` is `calls` (it calls a function that changed), `refers` (it uses the module without a call that tells) or `elsewhere` (it only calls functions the change leaves alone). `protection` is `direct` (a test refers to it or mirrors its path), `named` (a test carries its name), `users` (only what uses it is tested) or `none`.
- `structural.unprotected`: files that call what changed and that no test reaches. Each one is a place the change can break unnoticed: recommend an integration test there.
- `structural.untested_entry_points`: command-line tasks and scripts that call what changed and have no test. Mention them after the unprotected files; they are run by hand, so a missing test there weighs less.
- `structural.radius`: files that call what changed, and those that use them, over the source files measured. Past the first step it is by file, so read it as an estimate from above; the direct callers are the firm part. `structural.upper_bound` is the same when every use of a changed file counts whatever the function; quote the radius, not the bound.
- `structural.functions`: the public functions the change affects, or `null` when it touches code outside functions and cannot be narrowed.
- `projects.reached` and `projects.affected`: projects of a monorepo that depend on the changed ones; `affected` is the list whose tests should run.
- `logical_radius.missing`: files that usually change together with the changed ones and are not in the change.
- `documentation.stale`: documents that describe what changed and were not updated. `signal` is `declared` (the document says it covers the file), `referenced` (it names the file; `gone` when the change deleted or moved it) or `co_changed` (history only). Recommend updating the declared and referenced ones.

### Dead References in Documentation
```bash
km docs refs [PATH] --format json
km docs refs [PATH] --format json --since-ref origin/main
```
Links, images and anchors of Markdown documents that lead nowhere, and paths in code spans the repository once had and no longer has. `missing` is `file`, `heading` or `path`. With `--since-ref`, only documents changed since the ref and references to files the change touched: run it on a branch that moves or deletes files to learn which documents still name them.

### Context of Coding Agents
```bash
km docs context [PATH] --format json
```
CLAUDE.md, AGENTS.md, rules, skills: `tokens` per file, `loads` (what each `agent` reads together in a directory, from the repository root down: `tokens` of the files whole, `loaded_tokens` of what fits in its budget, `left_out` with the files shadowed, truncated or over budget), `rules` (lines that ask), `repeated` lines across files, `dead_references`. Point at the largest loads and at what is repeated.

### Links Between Notes
```bash
km docs links [PATH] --format json
```
The graph of a knowledge base: `broken` links, `orphans` no note links to, `hubs` most linked to, and `groups` of notes linked among themselves (the first is the largest).

### Documents Behind the Code (requires git)
```bash
km docs stale [PATH] --format json --top 20
```
Documents whose described code (files they cover or name) changed after them, with `days_behind`, `commits` and the files. Suggest updating the furthest behind, or adding them to `[docs] ignore` when they record history.

### Security Smells of Infrastructure
```bash
km infra smells [PATH] --format json
km infra smells [PATH] --format json --since-ref origin/main
```
Terraform, Dockerfiles, CI workflows, Compose, Kubernetes and Ansible files, each with its `smells` (`kind`, `line`, `detail`). Report `hard_coded_secret`, `empty_password`, `admin_by_default`, `unrestricted_address` and `ci_permissions` first; `unpinned`, `http_without_tls` and `weak_cryptography` after; `suspicious_comment` last. Secret values are never in the output: point at the line and suggest a secret store or a variable.

## Analysis Workflow

1. Start with `km score` for the overall health grade
2. Run `km loc` for project size and language breakdown
3. Use `km cogcom`, `km cycom` and `km miv` to find the most complex/unmaintainable files
4. Run `km hotspots` to find high-risk change-prone files
5. Check `km dups` for code duplication opportunities
6. Optionally run `km knowledge` and `km tc` for team/architecture insights
7. Use `km score diff --git-ref HEAD~N` to track score changes over time
8. To review a branch or a pull request, run `km impact` and report first the files that still use what the change removes (`structural.removed`), then the unprotected files, then the copies of changed values (`copies`)
9. Run `km docs refs` to find documentation that names files or headings that are gone, and `km docs stale` for documents behind their code
10. Run `km infra smells` on repositories with Terraform, Dockerfiles, CI workflows or Kubernetes manifests

## Output Format

Produce a structured report with:
- **Overview**: Project size, languages, overall grade
- **Code Health**: Score breakdown by dimension
- **Complexity Hotspots**: Worst files by complexity
- **Maintainability**: Files hardest to maintain
- **Key Findings**: Notable patterns and risks
- **Recommendations**: Prioritized, actionable suggestions

Reference specific file names and metric values. Be concise but thorough.
"#;

/// Install the `km-analyze` skill for the given AI provider.
///
/// Prompts the user to choose between project-level and user-level
/// installation, creates the directory structure, and writes the skill file.
/// Currently only the `claude` provider is supported.
pub fn install(provider: &str, with_permissions: bool) -> Result<(), Box<dyn std::error::Error>> {
    if provider != "claude" {
        return Err(format!("Unsupported provider: {provider}. Supported: claude").into());
    }

    println!("Where do you want to install the km skill?");
    println!("  1) Project-level (.claude/skills/km-analyze/)");
    println!("  2) User-level (~/.claude/skills/km-analyze/)");
    print!("Choose [1/2]: ");
    io::stdout().flush()?;

    let mut choice = String::new();
    io::stdin().read_line(&mut choice)?;
    let choice = choice.trim();

    let (skill_dir, project_root) = match choice {
        "1" => {
            // Find the git repo root so the skill is installed at the project root
            // even when invoked from a subdirectory.
            let repo = git2::Repository::discover(".")
                .map_err(|_| "Could not find a git repository. Run from a project directory or use option 2 (user-level).")?;
            let workdir = repo
                .workdir()
                .ok_or("Could not determine repository working directory")?;
            (
                workdir.join(".claude/skills/km-analyze"),
                Some(workdir.to_path_buf()),
            )
        }
        "2" => {
            let home = std::env::var("HOME").map_err(|_| "Could not determine home directory")?;
            (PathBuf::from(home).join(".claude/skills/km-analyze"), None)
        }
        _ => return Err("Invalid choice. Please enter 1 or 2.".into()),
    };

    fs::create_dir_all(&skill_dir)?;
    let skill_path = skill_dir.join("SKILL.md");
    fs::write(&skill_path, SKILL_CONTENT)?;

    println!("Skill installed at: {}", skill_path.display());
    println!("Claude Code will now be able to use km for code analysis.");

    if with_permissions {
        if let Some(root) = project_root {
            super::permissions::install(&root)?;
        } else {
            eprintln!(
                "warning: --with-permissions only applies to project-level installs, skipping"
            );
        }
    }

    Ok(())
}
