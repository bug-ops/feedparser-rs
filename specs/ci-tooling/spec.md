---
aliases:
  - CI Tooling
tags:
  - sdd
  - spec
  - ci
created: 2026-12-14
status: permanent
related:
  - "[[constitution]]"
  - "[[ci-tooling/plan]]"
---

# Feature: CI and Developer Tooling

## 1. Overview

One definition of the project checks, run by CI and by contributors: [mise](https://mise.jdx.dev)
tasks with locked tool versions (`.config/mise/`), replacing cargo-make and `Makefile.toml` (#733).

### Out of Scope

Running `release.yml` and `fuzz.yml` through mise; managing Rust toolchains (rustup does).

## 2. User Stories

### US-001: Same checks locally and in CI

AS A contributor I WANT the commands CI runs SO THAT a local pass predicts a CI pass.

```
GIVEN a clean checkout with rustup toolchains
WHEN `mise trust && mise install --locked && mise run ci` runs
THEN every CI check of the default environment runs
```

## 3. Functional Requirements

### FR-001

WHEN a non-Rust tool is needed THE SYSTEM SHALL take it from `.config/mise/config.toml` and its lock
file: Node.js, pnpm, Python, uv, cargo-deny, cargo-nextest, gitleaks, cargo-llvm-cov and
cargo-semver-checks. Lock files carry a SHA-256 checksum for every entry on four platforms.
Python and Node.js matrix legs other than the default use one `config.<env>.toml` each (`py311` to
`py314`, `py314t`, `py315t`, `node24`); free-threaded interpreters come from uv.

**Priority**: must

### FR-002

WHEN a CI check of `ci.yml` runs THE SYSTEM SHALL run it through a mise task, and `mise run ci`
SHALL run the checks sequentially. Listed exceptions: `dorny/paths-filter`, the codecov upload, the
Windows Defender step, `Swatinem/rust-cache`, `dtolnay/rust-toolchain`; `release.yml`, `fuzz.yml`
and the CodeQL, labeler and auto-merge workflows do not use mise tasks.

**Priority**: must

### FR-003

WHEN `ci.yml` or `copilot-setup-steps.yml` installs mise THE SYSTEM SHALL pin the action by commit
SHA, the mise version and the SHA-256 of the mise binary per runner, install only the job's tools
with the lock files, and not auto-install tools while a task runs.

**Priority**: must

### FR-004

WHEN Python test dependencies are installed THE SYSTEM SHALL install them from the hashed `uv.lock`
(`dev` group, `uv ... --locked`) (#729).

**Priority**: must

### FR-005

WHEN the Python tasks build the extension THE SYSTEM SHALL remove older wheels, build one wheel for
the selected interpreter and install it with `--no-index`, so a published wheel of the same version
cannot be tested instead.

**Priority**: must

### FR-006

WHEN a change touches `.cargo/**`, `clippy.toml` or `.config/mise/**` THE SYSTEM SHALL run the CI
test jobs (#734).

**Priority**: must

### FR-007

WHEN a pull request touches `.github/workflows/release.yml`, or the workflow is dispatched by hand,
THE SYSTEM SHALL run the release build jobs, free-threaded wheel legs included, and SHALL NOT run
the crates.io, PyPI, npm or GitHub release jobs, which run only for a pushed `v*` tag (#731).

**Priority**: must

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

### FR-009

The repository SHALL ignore build and coverage task outputs and secret-shaped files (#743); the
binding READMEs SHALL describe development through the mise tasks (#744); `lint:node` SHALL report
no warning, with `biome.json` matching the locked biome version (#745).

**Priority**: should

### FR-010

WHEN a change touches `formal/**`, the classifier or the resolver THE SYSTEM SHALL build the Lean
proofs, verify them with the gate in a separate job and compare the Rust code with the oracle, all
three part of `ci-success`. The gate scripts are not vendored: `formal/fetch-gate.sh` fetches them at
a pinned commit. `formal.yml` runs the long differential run, all of IPv4, the L3 refinement and the
IANA registry diff, nightly and by hand; its L3 jobs also run on pull requests that touch what they
check, outside `ci-success` (#748).

**Priority**: must

### FR-011

WHEN the Rust doctests run THE SYSTEM SHALL also run those of the core crate with
`--no-default-features` (mise `test:doc`), so an example that needs `http` is gated on it (#773).

**Priority**: must

### FR-012

WHEN a test asserts linear running time THE SYSTEM SHALL use the shared
`tests/common/linear.rs`, which measures thread CPU time on unix (`rustix`, wall clock elsewhere) and
passes if any of a few attempts is within the bound (#766).

WHEN a test asserts an absolute time bound on parsing or sanitizing THE SYSTEM SHALL measure thread
CPU time with `tests/common/thread_time.rs` (wall clock on Windows), so host load does not count
(#783). A bound on a network timeout stays on wall clock.

**Priority**: should

### FR-013

The `run` scripts of `ci.yml` SHALL NOT expand `${{ }}` expressions; values reach them through
`env` (#765).

**Priority**: must

### FR-014

WHEN the L3 refinement is checked THE SYSTEM SHALL document that the downloaded Mathlib `.olean`
cache is trusted without replay and that the L2 proofs do not use Mathlib
(`formal/Extracted/scripts/check-axioms.sh`, `CONTRIBUTING.md`) (#770). The scheduled all-of-IPv4
job SHALL time out after 20 minutes, twice the one measured duration (#772).

**Priority**: should

### FR-015

WHEN a pull request from a branch of this repository is opened, updated or reopened THE SYSTEM SHALL
label it with `labeler.yml`, triggered by `pull_request` (#795). Fork pull requests are skipped, not
failed, since their token is read-only. The workflow file comes from the pull request's merge commit,
so a Dependabot bump of an action used there runs the new version with `pull-requests: write` before
review.

**Priority**: should

### FR-016

WHEN the `changes` job of `ci.yml` has any result other than `success` THE SYSTEM SHALL fail
`CI Success`, since the jobs filtered by its outputs are then skipped and skipped counts as passed
(#806).

**Priority**: must

### FR-017

WHEN `lint:doc` runs THE SYSTEM SHALL also document the core crate with `--no-default-features`, with
rustdoc warnings denied (#799).

**Priority**: should

### FR-018

WHEN `ci.yml` runs the Rust tests on Linux THE SYSTEM SHALL also compile the test targets of
`feedparser-rs` and `feedparser-rs-cli` without `--all-features` (`cargo test --no-run`), as
`release.yml` tests them, so a test that needs an optional feature must be gated on it (#816).

**Priority**: must

### FR-019

WHEN `release.yml` tests the published crates before publishing to crates.io THE SYSTEM SHALL run
the release-profile tests with LTO off and 16 codegen units: with LTO every test binary is linked
separately and the run does not fit the job timeout (#816).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-SEC-001

Tool integrity rests on the lock file checksums and the pinned mise binary hash. Post-quantum gap,
tracked in #692: mise verifies tool provenance with classical (ECDSA) signatures, and its downloads
and uv's free-threaded Python downloads use TLS with an unproven key exchange group.

## 5. Data Model

Tasks: `fmt`, `fmt:{rust,python,node,check}`, `lint:{clippy,doc,python,node}`, `secrets`, `deny`,
`audit:node`, `test:{rust,doc,python,python:rust,node,node:rust}`, `build:{python,node}`,
`check:node-generated`, `coverage:{rust,python,node}`, `msrv`, `semver`, `formal`,
`formal:{build,diff,gate}`, `ci`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| A CI job's task needs a tool not in its `install_args` | The job fails |
| Windows runner | Each `run` entry is one command without quotes (`cmd /c`) |
| Release leg fails on a pull request | Release is not part of `ci-success`; the failure does not block the merge gate |
| A person rebases or amends a Dependabot branch | Auto-merge is not enabled; if it was enabled, it is disabled (FR-008) |
| A person pushes while auto-merge is on and CI runs | Disabled best effort (FR-008) |
| Dependabot updates a GitHub Action | The workflow does not run; merged by hand (FR-008) |
| "Detect Changes" fails, is cancelled or is skipped | `CI Success` fails (FR-016) |
| The job that disables auto-merge fails or starts late | Best effort: it is not a required check |
| Pull request from a fork | The labeler job is skipped; the pull request stays unlabelled (FR-015) |

## 7. Success Criteria

| ID | Metric | Target |
|----|--------|--------|
| SC-001 | `mise install --locked && mise run ci` on a clean macOS or Linux checkout | passes |
| SC-002 | CI on a `full-ci` pull request, Windows and free-threaded legs included | green |
| SC-003 | Release build jobs before a tag | green |

SC-001 to SC-003 were not verified when this spec was written: the tasks passed on a working tree,
not a clean checkout, and no CI or release run of this change existed yet.

## 8. Agent Boundaries

### Always
- Add a CI check as a mise task; after a tool change run `mise lock` for the default and every
  environment.
- On a mise bump update the version and the three binary hashes together.

### Ask First
- Adding a tool or a new CI exception to FR-002.

### Never
- Publish from a pull request or a manual dispatch.

## 9. Known Discrepancies and Open Items

- Some tests outside `tests/common/linear.rs` keep absolute wall-clock bounds (#783); the CLI tests
  keep none (#805).
- The auto-merge of FR-008 can be confirmed only on the first cargo, npm or pip patch or minor
  Dependabot pull request after #806 lands. A merge made with `GITHUB_TOKEN` should start no
  workflow on `main`, and re-enabling auto-merge after a Dependabot rebase is untested.
- The label step for major updates uses a label that does not exist, as do labels in
  `dependabot.yml` (#808).
- The `run` script of `ci-success` expands `${{ needs.*.result }}` directly, against FR-013; the
  values are GitHub's fixed result names, not contributor input (#818).
- Contributor instructions name `cargo make` tasks that no longer exist (#810).
- Coverage, benchmarks and helper targets of the former `Makefile.toml` without a task are run with
  cargo directly.

## See Also

- [[MOC-specs]]
