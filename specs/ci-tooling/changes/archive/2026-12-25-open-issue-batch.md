---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: open-issue-batch (ci-tooling)

> [!info]
> Merged into the spec. Change set: #806, #799.

## ADDED

### FR-016

WHEN the `changes` job of `ci.yml` has any result other than `success` THE SYSTEM SHALL fail
`CI Success`, since the jobs filtered by its outputs are then skipped and skipped counts as passed
(#806).

**Priority**: must

### FR-017

WHEN `lint:doc` runs THE SYSTEM SHALL also document the core crate with `--no-default-features`, with
rustdoc warnings denied (#799).

**Priority**: should

## MODIFIED

### FR-008

Old:

~~~text
### FR-008

WHEN the auto-merge workflow runs for a patch or minor update THE SYSTEM SHALL enable auto-merge only
if the pull request author is `dependabot[bot]`, the head repository is this repository, the
triggering actor is `dependabot[bot]` (#713), every commit of the pull request has author
`dependabot[bot]`, committer `web-flow` and a verified signature, and the last listed commit is the
head commit of the event. The merge request SHALL be pinned to that head commit
(`--match-head-commit`). If a commit check fails, or the commits cannot be listed, the job SHALL fail
without enabling auto-merge.

WHEN an actor other than `dependabot[bot]` pushes to a Dependabot pull request whose head repository
is this repository THE SYSTEM SHALL disable auto-merge if it is enabled.

**Priority**: must
~~~

New:

~~~text
### FR-008

WHEN a Dependabot pull request that changes no file under `.github/workflows/` is opened, updated or
reopened THE SYSTEM SHALL run the auto-merge workflow (`pull_request`, `paths-ignore`). For a patch
or minor update it SHALL enable auto-merge only if the pull request author is `dependabot[bot]`, the
head repository is this repository, the triggering actor is `dependabot[bot]` (#713), every commit of
the pull request has author `dependabot[bot]`, committer `web-flow` and a verified signature, and the
last listed commit is the head commit of the event. The merge request SHALL be pinned to that head
commit (`--match-head-commit`). If a commit check fails, or the commits cannot be listed, the job
SHALL fail without enabling auto-merge.

WHEN an actor other than `dependabot[bot]` pushes to a Dependabot pull request whose head repository
is this repository THE SYSTEM SHALL disable auto-merge if it is enabled.

- The workflow has no wait step (#806): the `main` ruleset requires `CI Success` from GitHub Actions
  and holds the merge. Without that required check `--auto` would merge at once.
- Updates that change workflow files are merged by hand: `GITHUB_TOKEN` cannot merge them. The
  filter is complete while Actions updates touch only `.github/workflows/` (no composite actions, no
  multi-ecosystem group).
- Auto-merge is on from the opening of the pull request, so for the whole CI run; a person's push in
  that time is stopped only by the best-effort disable job. Accepted, since whoever can push can also
  merge.
- `fuzz.yml` is not a required check: a cargo update that makes a fuzz target crash can merge by
  itself, and no required check builds the fuzz crate for a change of `fuzz/Cargo.lock` only.
  Accepted.

**Priority**: must
~~~

### Edge cases

Old:

~~~text
| A person rebases or amends a Dependabot branch | Auto-merge is not enabled; if it was enabled, it is disabled (FR-008) |
~~~

New:

~~~text
| A person rebases or amends a Dependabot branch | Auto-merge is not enabled; if it was enabled, it is disabled (FR-008) |
| A person pushes while auto-merge is on and CI runs | Disabled best effort (FR-008) |
| Dependabot updates a GitHub Action | The workflow does not run; merged by hand (FR-008) |
| "Detect Changes" fails, is cancelled or is skipped | `CI Success` fails (FR-016) |
~~~

### Section 9

Old:

~~~text
- Some tests outside `tests/common/linear.rs` keep absolute wall-clock bounds (#783).
- As of 2026-12-24 the auto-merge workflow does not start (`startup_failure`): GitHub's default event
  policy blocks `pull_request_target`, so FR-008 is not in effect until the trigger is allowed or the
  workflow is redesigned. `dependabot-automerge.yml` keeps that trigger (only the labeler moved,
  FR-015), so the maintainer has to allow it in the repository's Actions policy (#806).
~~~

New:

~~~text
- Some tests outside `tests/common/linear.rs` keep absolute wall-clock bounds (#783); the CLI tests
  keep none (#805).
- The auto-merge of FR-008 can be confirmed only on the first cargo, npm or pip patch or minor
  Dependabot pull request after #806 lands. A merge made with `GITHUB_TOKEN` should start no
  workflow on `main`, and re-enabling auto-merge after a Dependabot rebase is untested.
- The label step for major updates uses a label that does not exist, as do labels in
  `dependabot.yml` (#808).
- The `run` script of `ci-success` expands `${{ needs.*.result }}` directly, against FR-013; the
  values are GitHub's fixed result names, not contributor input.
- Contributor instructions name `cargo make` tasks that no longer exist (#810).
~~~
