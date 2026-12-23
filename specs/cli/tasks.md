---
aliases:
  - CLI Tasks
tags:
  - sdd
  - tasks
  - cli
  - planned
created: 2026-12-23
status: draft
related:
  - "[[cli/spec]]"
  - "[[cli/plan]]"
---

# Tasks: Command Line Tool and Agent Skill

> [!warning] Planned
> No task is started.

```mermaid
graph TD
    T001 --> T002 --> T004
    T001 --> T003 --> T004
    T004 --> T005 --> T006
    T006 --> T007
    T006 --> T008
    T008 --> T009
```

### T001: Crate scaffold, arguments and errors

**Context**: Workspace member with the output channel and exit codes fixed first.
**Spec reference**: [[cli/spec]] FR-001, FR-002, FR-004, FR-012, NFR-CMP-001
**Acceptance criteria**:
- [ ] `fprs` builds with inherited lints, `forbid(unsafe_code)` and MSRV 1.100.0
- [ ] Argument errors print a `usage` document and exit 2
- [ ] Every `ErrorCode` has one exit status, set by an exhaustive match
- [ ] `ci.yml` filter `rust-core` includes the crate

**Dependencies**: none
**Files**: `Cargo.toml`, `crates/feedparser-rs-cli/`, `.github/workflows/ci.yml`
**Complexity**: medium

### T002: Loading sources

**Spec reference**: [[cli/spec]] FR-002, FR-003, FR-006, FR-011, FR-012
**Acceptance criteria**:
- [ ] URL, path and stdin load with a 32 MiB bound
- [ ] Each `FetchError` variant maps to its code; unit tests cover all
- [ ] 304 succeeds; an HTML page and empty input give `nothing_extractable`
- [ ] A loopback URL gives `blocked_address`

**Dependencies**: T001
**Files**: `src/source.rs`, `src/error.rs`
**Complexity**: medium

### T003: Ids and text

**Spec reference**: [[cli/spec]] FR-007, FR-009, FR-010, FR-013
**Acceptance criteria**:
- [ ] Ids are pinned by known-value tests and do not depend on entry order
- [ ] Duplicate source ids with different content get different ids
- [ ] `<p>a</p><p>b &amp; c</p>` becomes two lines with a literal `&`
- [ ] Plain-typed values are not stripped or decoded
- [ ] Caps cut on character boundaries; unsafe validators become `null`

**Dependencies**: T001
**Files**: `src/id.rs`, `src/text.rs`
**Complexity**: medium

### T004: `fetch`

**Spec reference**: [[cli/spec]] US-001, US-003, FR-005, FR-009
**Acceptance criteria**:
- [ ] Members match FR-005
- [ ] A feed with maximal strings stays within 65536 bytes and sets `truncated`

**Dependencies**: T002, T003
**Files**: `src/output.rs`, `src/main.rs`
**Complexity**: low

### T005: `show`

**Spec reference**: [[cli/spec]] US-002, FR-008, FR-009
**Acceptance criteria**:
- [ ] Every id from `fetch` over the fixtures is found
- [ ] An unknown id gives `entry_not_found`, exit 3
- [ ] `--max-chars` and the byte bound set `truncated`

**Dependencies**: T004
**Files**: `src/output.rs`, `src/main.rs`
**Complexity**: low

### T006: End-to-end tests

**Spec reference**: [[cli/spec]] SC-001 to SC-004
**Acceptance criteria**:
- [ ] `tests/cli.rs` checks one JSON document per run and every reachable exit code
- [ ] A closed stdout does not panic
- [ ] Manual run on the feeds of #759 recorded against SC-003

**Dependencies**: T005
**Files**: `crates/feedparser-rs-cli/tests/cli.rs`
**Complexity**: medium

### T007: Skill

**Spec reference**: [[cli/spec]] FR-014
**Acceptance criteria**:
- [ ] Front matter and body satisfy FR-014, with no `allowed-tools` entry for the command
- [ ] Every command in the body runs against the built binary

**Dependencies**: T006
**Files**: `skills/reading-feeds/SKILL.md`
**Complexity**: low

### T008: Documentation and release wiring

**Spec reference**: [[cli/spec]] FR-015
**Acceptance criteria**:
- [ ] `README.md`, crate README, `CONTRIBUTING.md`, `CHANGELOG.md` and the constitution updated
- [ ] `release.yml` publishes the CLI after the core; publish jobs stay gated on tags
- [ ] `codecov.yml` and labeler cover the crate; `cargo deny check` passes

**Dependencies**: T006
**Files**: `.github/workflows/release.yml`, `codecov.yml`, `.github/labeler.yml`, documentation
**Complexity**: medium

### T009: Prebuilt archives (after the contract is stable)

**Spec reference**: [[cli/spec]] FR-015
**Acceptance criteria**:
- [ ] Release attaches archives that `cargo binstall` installs

**Dependencies**: T008
**Files**: `.github/workflows/release.yml`
**Complexity**: medium

## See Also

- [[MOC-specs]]
