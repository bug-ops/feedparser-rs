---
aliases:
  - CLI Tasks
tags:
  - sdd
  - tasks
  - cli
created: 2026-12-23
status: permanent
related:
  - "[[cli/spec]]"
  - "[[cli/plan]]"
---

# Tasks: Command Line Tool and Agent Skill

> [!info]
> T001 to T008 are done; T009 is deferred until the output contract is stable.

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
- [x] `fprs` builds with inherited lints, `forbid(unsafe_code)` and MSRV 1.100.0
- [x] Argument errors print a `usage` document and exit 2
- [x] Every `ErrorCode` has one exit status, set by an exhaustive match
- [x] `ci.yml` filter `rust-core` includes the crate

**Dependencies**: none
**Files**: `Cargo.toml`, `crates/feedparser-rs-cli/`, `.github/workflows/ci.yml`
**Complexity**: medium

### T002: Loading sources

**Spec reference**: [[cli/spec]] FR-002, FR-003, FR-006, FR-011, FR-012
**Acceptance criteria**:
- [x] URL, path and stdin load with a 32 MiB bound
- [x] Each `FetchError` variant maps to its code; unit tests cover all
- [x] 304 succeeds; an HTML page and empty input give `nothing_extractable`
- [x] A loopback URL gives `blocked_address`

**Dependencies**: T001
**Files**: `src/source.rs`, `src/error.rs`
**Complexity**: medium

### T003: Ids and text

**Spec reference**: [[cli/spec]] FR-007, FR-009, FR-010, FR-013
**Acceptance criteria**:
- [x] Ids are pinned by known-value tests and do not depend on entry order
- [x] Duplicate source ids with different content get different ids
- [x] `<p>a</p><p>b &amp; c</p>` becomes two lines with a literal `&`
- [x] Plain-typed values are not stripped or decoded
- [x] Caps cut on character boundaries; unsafe validators become `null`

**Dependencies**: T001
**Files**: `src/id.rs`, `src/text.rs`
**Complexity**: medium

### T004: `fetch`

**Spec reference**: [[cli/spec]] US-001, US-003, FR-005, FR-009
**Acceptance criteria**:
- [x] Members match FR-005
- [x] A feed with maximal strings stays within 65536 bytes and sets `truncated`

**Dependencies**: T002, T003
**Files**: `src/output.rs`, `src/main.rs`
**Complexity**: low

### T005: `show`

**Spec reference**: [[cli/spec]] US-002, FR-008, FR-009
**Acceptance criteria**:
- [x] Every id from `fetch` over the fixtures is found
- [x] An unknown id gives `entry_not_found`, exit 3
- [x] `--max-chars` and the byte bound set `truncated`

**Dependencies**: T004
**Files**: `src/output.rs`, `src/main.rs`
**Complexity**: low

### T006: End-to-end tests

**Spec reference**: [[cli/spec]] SC-001 to SC-004
**Acceptance criteria**:
- [x] `tests/acceptance_cli*.rs` check one JSON document per run and every exit code
- [x] A closed stdout does not panic
- [x] Manual run on the feeds of #759 recorded against SC-003

**Dependencies**: T005
**Files**: `crates/feedparser-rs-cli/tests/`
**Complexity**: medium

### T007: Skill

**Spec reference**: [[cli/spec]] FR-014
**Acceptance criteria**:
- [x] Front matter and body satisfy FR-014, with no `allowed-tools` entry for the command
- [x] Every command in the body runs against the built binary

**Dependencies**: T006
**Files**: `skills/reading-feeds/SKILL.md`
**Complexity**: low

### T008: Documentation and release wiring

**Spec reference**: [[cli/spec]] FR-015
**Acceptance criteria**:
- [x] `README.md`, crate README, `CONTRIBUTING.md`, `CHANGELOG.md` and the constitution updated
- [x] `release.yml` publishes the CLI after the core; publish jobs stay gated on tags
- [x] `codecov.yml` and labeler cover the crate; `cargo deny check` passes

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

### T010: Separate words at block starts and table cells

**Spec reference**: [[cli/spec]] FR-010
**Acceptance criteria**:
- [x] Block tags and cells no longer join words (#769)

**Dependencies**: T006
**Files**: src/text.rs
**Complexity**: low

### T011: Host check of other schemes and scheme-relative ports

**Spec reference**: [[cli/spec]] FR-016
**Acceptance criteria**:
- [x] `scheme://`, `ftp:` and `feed:`-wrapped links are checked (#775); `:443` is kept (#776)

**Dependencies**: T006
**Files**: src/output.rs
**Complexity**: low

### T012: Timeout and failed-write tests

**Spec reference**: [[cli/spec]] FR-012
**Acceptance criteria**:
- [x] `timeout` code unit test and Linux `/dev/full` test added (#774)

**Dependencies**: T006
**Files**: src/error.rs, tests/
**Complexity**: low

### T013: Keep word boundaries at block elements that sanitizing removes

**Spec reference**: [[cli/spec]] FR-003, FR-010
**Acceptance criteria**:
- [x] Dropped block tags separate words; lookalikes, plain values and raw-text content are unchanged (#784)
- [x] The feed is sanitized after renaming, with the same limits

**Dependencies**: T010
**Files**: `crates/feedparser-rs-cli/src/source.rs`, `src/text.rs`
**Complexity**: low

### T014: Host check of links with no scheme or no `//`

**Spec reference**: [[cli/spec]] FR-016
**Acceptance criteria**:
- [x] Refused hosts are dropped whatever the number of slashes, and without a scheme
- [x] `{}` and `[]` where a client reads the host are dropped; IPv6 brackets are kept
- [x] A bare `mailto:user@host` is kept; the length cap precedes the `feed:` walk

**Dependencies**: T011
**Files**: src/output.rs, README.md
**Complexity**: medium

### T015: Rename block tags only where the parser reads them

**Spec reference**: [[cli/spec]] FR-010
**Acceptance criteria**:
- [x] Raw-text openers in comments, `script`, `style` and attributes no longer stop the renaming
- [x] A stray renamed end tag does not close a real `div`; `svg` and `math` content stays hidden
- [x] A missing raw text end tag is searched for once (#792)

**Dependencies**: T013
**Files**: `crates/feedparser-rs-cli/src/text.rs`
**Complexity**: medium

## Block boundaries from the parsed tree

### T016: Take word boundaries from the sanitizer

**Spec reference**: [[cli/spec]] FR-003, FR-010
**Acceptance criteria**:
- [x] `sanitize_feed_keeping_blocks` replaces the block renaming scanner (#804)
- [x] No wall-clock bound is left in the CLI tests, and `cargo mutants` on `text.rs` leaves no survivor (#805)

**Dependencies**: [[safety/tasks]]
**Files**: `crates/feedparser-rs-cli/src/{text,source}.rs`
**Complexity**: medium

## See Also

- [[MOC-specs]]
