---
aliases:
  - Core Parsing Tasks
tags:
  - sdd
  - tasks
  - parser
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
  - "[[core-parsing/plan]]"
---

# Tasks: Core Parsing

> [!info]
> Ticked items were verified in the code at `460bf69` or by the change that ticked them.

## Implemented

- [x] T001: Entry points and `ParseOptions` (FR-001)
- [x] T002: Format detection and unknown-format result (FR-002, FR-003)
- [x] T003: RSS 0.9x/2.0 parser (FR-007 to FR-009)
- [x] T004: Atom 0.3/1.0 parser (FR-010, FR-011)
- [x] T005: RSS 1.0 parser (FR-012)
- [x] T006: Recovery and bozo reporting (FR-004 to FR-006, FR-015)
- [x] T007: Entry and feed size limits (FR-013, FR-014)
- [x] T010: Remove `unreachable!()` re-destructuring (#544)

## Open

- [ ] T008: Parse unlisted RSS versions (#551)
  - [ ] A `version="2.01"` document yields its title and entries
- [ ] T009: Fix `compat::is_valid_version` (#558)
- [ ] T011: Align crate docs with detection behaviour (#559)

## See Also

- [[MOC-specs]]
