# Reading the base of a pull request with older `gh` releases

## Problem

`km impact --pr N` runs `gh pr view N --json baseRefOid,headRefOid,mergeCommit`
(`src/impact/pr.rs`, `info`). `gh` 2.45.0, the package of Ubuntu 24.04 LTS, has
`headRefOid` and `mergeCommit` but no `baseRefOid`, so the command fails before
anything is measured.

The goal is that `--pr` works with 2.45.0, with no change in what is measured.

## Design

Ask `gh pr view` only for what every supported release has, and read the base
SHA from the REST API:

1. `gh pr view N --json headRefOid,mergeCommit,url`
2. `gh api --hostname HOST repos/OWNER/REPO/pulls/N`, taking `base.sha`

`HOST`, `OWNER` and `REPO` come from the `url` of the first answer
(`https://HOST/OWNER/REPO/pull/N`).

Naming the repository from `url`, instead of the `{owner}/{repo}` placeholders
of `gh api`, keeps both calls on the same pull request. `gh pr view` and
`gh pr diff` choose the repository themselves (forks, `gh repo set-default`,
GitHub Enterprise hosts), and `gh api` is not assumed to choose the same way.

### Changes in `src/impact/pr.rs`

- `info` makes the two calls and returns the same `PrInfo` as today. `plan`,
  `patch` and `Change::from_pull_request` do not change.
- The answer of `pr view` gets its own type (`head_ref_oid`, `merge_commit`,
  `url`); the REST answer, another with only `base.sha`. `serde` ignores the
  rest, so `--jq` is not needed.
- A small pure function splits `url` into host, owner and repository. A URL of
  another shape is an error, `unexpected answer from ...`, as for bad JSON.
- A failure of either call is reported by `run` as today, with the command that
  failed.

### Why `base.sha` serves

The base is used in two places: `Plan::Refs.since` and `Plan::Patch.base`. Both
go through the merge base with the other end (`diff_stats_between`,
`co_change_history`), so the result does not depend on which commit of the base
branch, short of one that already holds the head, is named. REST `base.sha` is
expected to be the value GraphQL calls `baseRefOid`; the implementation should
confirm it on one open and one merged pull request.

## Alternatives rejected

- **One `gh api` call for all three values.** It saves a request, but REST
  `merge_commit_sha` is not GraphQL `mergeCommit`: on an open pull request it
  can hold a test merge commit, so it would have to be read together with
  `merged`. It also leaves the choice of repository and host to `gh api`.
- **Keep `baseRefOid` and fall back on "Unknown JSON field".** Two paths to
  test, chosen by the text of an error message.
- **Check `gh --version` and name a minimum.** The error is clearer, but `--pr`
  still does not work with the `gh` of Ubuntu 24.04.
- **Use `baseRefName` and a local ref.** The local branch may be stale or
  missing.

## Cost

One more request to GitHub per `--pr` run, under the same authentication.

## Tests

No test calls the real `gh`.

- `src/impact/testdata/fake-gh` picks its answer file by `$2`, which for
  `gh api` is `--hostname`. It should answer from a file named `api` when `$1`
  is `api`. It also overwrites `args` on each call; it should append, so both
  commands can be asserted. Its exit status should come from `status-api` for
  `gh api` when that file exists, so a test can have `pr view` succeed and
  `gh api` fail, and check that the error names the `api` command.
- `pr_test.rs`: `info` asks for exactly the two commands above; a URL of an
  Enterprise host reaches `--hostname`; a URL of another shape, and an `api`
  answer without `base.sha`, are errors. The JSON of the `plan` tests is built
  from the new types.
- `source_test.rs`: `fake_gh` and `view` write both answers. What each test
  expects of the resolution stays the same.

A manual run of `km impact --pr N` with `gh` 2.45.0, on an open and on a merged
pull request, closes the item.

## Documentation

`README.md`, `LEEME.md` and the long help say that `--pr` needs `gh`, without
naming its calls for the commits, so they do not change.
