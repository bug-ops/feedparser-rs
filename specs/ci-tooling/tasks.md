---
aliases:
  - CI Tooling Tasks
tags:
  - sdd
  - tasks
  - ci
created: 2026-12-14
status: permanent
related:
  - "[[ci-tooling/spec]]"
  - "[[ci-tooling/plan]]"
---

# Tasks: CI and Developer Tooling

## Implemented

- [x] T001: mise tools, environments and lock files (FR-001) (#733)
- [x] T002: Tasks for every CI check, `Makefile.toml` removed, CI and Copilot setup run through mise (FR-002, FR-003, FR-005) (#733)
- [x] T003: Hashed Python test dependencies from `uv.lock` (FR-004) (#729)
- [x] T004: Test jobs run for `.cargo/` and `clippy.toml` changes (FR-006) (#734)
- [x] T005: Release triggers for pull requests and dispatch, publish jobs gated on tags (FR-007) (#731)

## Open

- [ ] T006: Pass `mise install --locked && mise run ci` on a clean checkout (SC-001)
- [ ] T007: Green `full-ci` run, Windows and free-threaded legs included (SC-002)
- [ ] T008: Green release build jobs on the pull request (SC-003)

## Backlog batch

- [x] T009: Gate auto-merge on author, head repository and actor (FR-008) (#713)
- [x] T010: Ignore rules, binding README development sections and biome configuration (FR-009) (#743, #744, #745)

## Document base and formal checks

- [x] T011: Formal proof jobs, mise `formal*` tasks and the `formal.yml` workflow (FR-010) (#748)

## Test and workflow hardening

- [x] T012: No expression expansion in the `ci.yml` run script (FR-013) (#765)
- [x] T013: Shared CPU-time linearity helper (FR-012) (#766)
- [x] T014: Document the Mathlib cache trust; IPv4 job timeout (FR-014) (#770, #772)
- [x] T015: Core doctests without default features (FR-011) (#773)

## CPU-time bounds

- [x] T016: Measure the remaining absolute time bounds in thread CPU time (FR-012) (#783)

## Auto-merge commit checks

- [x] T017: Check every commit, pin the head commit on merge, disable auto-merge on a push by another actor (FR-008)
- [ ] T018: Observe both auto-merge jobs running on a Dependabot pull request (FR-008)

## Labeler trigger

- [x] T019: Run the labeler on `pull_request`, for this repository's branches only (FR-015) (#795)
- [ ] T020: Observe the labeler labelling a same-repository pull request and skipping a fork one (FR-015)

## Auto-merge trigger, CI gate and doc build

- [x] T021: Trigger auto-merge on `pull_request` with `paths-ignore` and drop the wait step (FR-008) (#806)
- [x] T022: Fail `CI Success` unless `changes` succeeded (FR-016) (#806)
- [x] T023: Document the core crate without default features in `lint:doc` (FR-017) (#799)
- [ ] T024: Pass the `needs.*.result` values of `ci-success` through `env` (FR-013) (#818)

## Release 0.9.1

- [x] T025: Gate the `serde` tests and compile the published crates' tests without `--all-features` in `ci.yml` (FR-018) (#816)
- [x] T026: Run the release-profile tests of `release.yml` with LTO off (FR-019) (#816)
- [ ] T027: Publish 0.9.1 to crates.io with a green `Crates: Verify` job (FR-019, [[cli/spec]] FR-015)

## See Also

- [[MOC-specs]]
