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
- [x] T008: Parse unlisted RSS versions (FR-002) (#551)
  - [x] A `version="2.01"` document yields its title and entries
- [x] T009: Fix `compat::is_valid_version` (#558)
- [x] T010: Remove `unreachable!()` re-destructuring (#544)
- [x] T012: Report Netscape-namespace RDF as `rss090` (FR-002, FR-012) (#581)
- [x] T013: `parse_str_with_options` for decoded text (FR-016) (#564)
- [x] T014: Reject oversized input before decoding (FR-014) (#577)
- [x] T015: No `max_entries` preallocation (NFR-PERF-002) (#574)
- [x] T016: Self-closing elements consume no sibling (FR-012, FR-017) (#582, #583)
- [x] T017: Keep the feed when a channel image has no URL (FR-007) (#584)
- [x] T018: Restrict `skipDays` and bound inherited authors (FR-007, FR-011)

## Open

- [ ] T011: Align crate docs with detection behaviour (#559)
- [ ] T019: Self-closing and empty element handling (#585, #586)
- [ ] T020: `xml:lang` on the `<rss>` root (#587)
- [ ] T021: `bozo` for unresolved entities everywhere (#588)
- [ ] T022: Split `parse_itunes_category` (NFR-MNT-001) (#592)

## See Also

- [[MOC-specs]]
