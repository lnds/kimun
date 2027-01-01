//! Long help of `km impact`.

/// What the command measures, from which sources, and how to read it.
pub const HELP: &str = "\
Measure the blast radius of a change: the part of the system that can behave
differently because of it, beyond the files it edits, and which part of that
no test protects.

The radius is measured at two levels, each as a count over a total: the
projects of the repository that depend on the changed ones, and the source
files that call the functions that changed. Two more measures describe the
change itself: how spread it is, and which files usually change with it.

The change to measure comes from one of four sources:
  --since-ref REF              from where REF and HEAD diverged to the working
                               tree: committed, uncommitted and untracked
  --since-ref A --until-ref B  what B brings since it diverged from A,
                               whatever is checked out
  --diff FILE                  a patch in git format; `-` reads stdin
  --pr NUMBER                  a GitHub pull request. Requires the GitHub CLI
                               (gh) installed and authenticated

It is always the change over the whole repository: PATH only locates it.
Generated files (lock files, minified assets) are ignored.

Between two refs, manifests and files are read from the tree of B. A patch is
measured against the working tree, where it is not applied: a project it
creates is not known, and its files have unknown reach. With --diff,
--since-ref only tells where the history consulted ends.

A pull request is measured from its own commits when this repository has
them, as between two refs. One merged by squash or rebase is measured from
its patch, fetched with `gh pr diff`, against the tree of the commit that
merged it. Otherwise its patch is measured like any other patch.

Blast radius -- projects reached through their manifests:
  A project is a directory with a manifest (Cargo.toml, package.json,
  mix.exs, go.mod, pyproject.toml, pubspec.yaml). The projects that depend on a changed one,
  directly or through others, are reached. A dev or test dependency reaches the dependent and
  stops there. The manifest or lock file of a workspace root reaches every
  project under it. Documentation, and the paths `[impact] inert` of
  .kimun.toml lists, reach nothing. Other changed files outside every project are listed
  apart: their reach is unknown. In a repository with a single project this
  level does not apply.

  --affected prints the projects to build and test, one per line: changed
  and reached. If a changed file is outside every project, all projects are
  printed. It reads the diff and the manifests only, not the history.

Blast radius -- source files that use what changed:
  Inside the projects the change affects, the dependency graph is read
  backwards from the changed files. In Elixir and Python the change is
  narrowed to the functions it touches (in Python, the top-level names of
  the module), and each file that uses the module either calls one of
  them, refers to the module without calling it, or is left out. A file
  that calls what changed and that no test reaches is reported: an
  integration test is probably missing. A test protects a file when it
  refers to it or sits at the same place (lib/a/b.ex, test/a/b_test.exs);
  less so when it only carries its name, or tests what uses it. Past the
  files that call what changed, Elixir is followed function by function;
  --max-distance N stops the radius N files away from the change.
  What the change removes is an origin too: a deleted file, a public
  function gone from a file that remains. The files that still use it are
  listed apart, since they break.
  Measured for Dart, Elixir, Go, JavaScript/TypeScript, Kaikai, Python and Rust.

Diffusion -- how spread the change is (Kamei et al., 2013):


  files, directories and subsystems (top-level directories) touched,
  lines added and deleted, and entropy: 0 when one file holds every
  modified line, 1 when all the files hold the same amount.

Logical radius -- files that usually change with the diff and are not in it
(Zimmermann et al., 2005):
  confidence = shared_commits / commits of the changed file
  A file is reported when a changed file reaches --min-confidence (0.5) with
  at least --min-shared (3) shared commits. History ends at the merge base:
  the commits of the diff are never evidence for themselves. Commits touching
  more than --max-changeset (30) files are ignored: a reformat or a rename
  across the project relates its files to each other by accident.

Documentation -- documents that describe what changed and were not updated:
  declared     covers: in the front matter, or [docs] covers in .kimun.toml
  referenced   names a changed file: a link, a path in a code span
  co_changed   usually changes with a changed file (taken from the
               logical radius)
  A document in the change is up to date; changelogs and [docs] ignore
  never are listed. --fail-on-stale-docs fails on a declared or referenced
  one; --format github annotates the changed files.

Copies of changed values -- groups of literals elsewhere that still hold
what the change replaced (a list of codes kept in sync by hand), first those
a comment says mirror the changed file. A hint, by values alone.

HTTP level (--http, heuristic) -- routes a Phoenix router no longer
declares, declares otherwise, or serves with an action that changed, and
the client calls of the repository that ask for them (Tesla, Req, Finch,
HTTPoison, fetch, axios, requests, httpx), by verb and the end of the path.
Calls whose path is built at run time are counted as unknown.

A changed file with no history (new, or outside --since) predicts nothing
and is listed apart. Test files are part of the analysis: a test that usually
changes with the code is a change worth expecting.

Requires a git repository. Files are followed across the renames detected
in history: the commits of a file before it was moved count for it under
its name where the history ends, and a move that leaves the content as it
was is no evidence. A rename is detected by how similar the file stays,
so a move in the commit of a heavy rewrite can be missed.

Examples:
  km impact --since-ref origin/main          # impact of the branch
  km impact --since-ref HEAD                 # impact of uncommitted work
  km impact --since-ref main --since 1y      # history of the last year only
  km impact --since-ref main --min-confidence 0.8
  km impact --since-ref main --max-changeset 50
  km impact --since-ref origin/main --affected   # projects to build and test
  km impact --since-ref main --until-ref feature # a branch, without checkout
  git diff main... | km impact --diff -             # a patch from stdin
  km impact --pr 123                             # a pull request (needs gh)
  km impact --since-ref main --format json   # everything, for tools and LLMs
  km impact --since-ref origin/main --fail-on-stale-docs   # docs follow code
  km impact --since-ref origin/main --http   # clients of changed routes";
