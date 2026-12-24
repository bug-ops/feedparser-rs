---
aliases:
  - JSON Feed Tasks
tags:
  - sdd
  - tasks
  - json-feed
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
  - "[[json-feed/plan]]"
---

# Tasks: JSON Feed

## Implemented

- [x] T001: JSON Feed 1.0/1.1 field mapping (FR-001 to FR-005, FR-008)
- [x] T002: Extension object capture and bounds (FR-006, FR-007) (#487)
- [x] T003: Expose `json_extensions` in Python and Node.js (#487)
- [x] T004: Detect JSON Feed from the whole document (FR-009) (#552, #580)
- [x] T005: Enforce per-collection limits (FR-010) (#554)
- [x] T006: Bound language length and inherited authors (FR-002, FR-004)
- [x] T007: Parse without a full document tree (FR-011, NFR-PERF-001) (#594)

- [x] T008: Bound extension values while reading them (FR-007, NFR-PERF-001) (#606)
- [x] T009: Apply `max_text_length` to every copied string (FR-012) (#607)
- [x] T010: Per-document memory budget and weighted object nodes for kept extension values (FR-007) (#617)
- [x] T012: Byte-accurate truncation of JSON strings (FR-012) (#618)
- [x] T013: Item `image` to `Entry.image` (FR-003) (#635)

- [x] T011: Capture extensions inside authors, attachments and hubs, without copying them to inheriting entries (FR-013) (#623)
- [x] T014: Item `id` numeric handling and mistyped-id `bozo` (FR-014) (#665)
- [x] T015: Keep leading data and set `bozo` on truncated JSON (FR-015) (#664)
- [x] T016: `json_extensions` on `Person`, `Link`, `Enclosure` in bindings (FR-013) (#659)
- [x] T017: Recognize a feed without a known `version` by its members (FR-009, FR-016) (#672)
- [x] T018: Keep numeric item ids as written (FR-014) (#675)

## Plain-text parity

- [x] T019: Plain-text titles, description and summaries (FR-005) (#694)
- [x] T020: Treat unacceptable URLs as absent (FR-017) (#683)
- [x] T021: Keep out-of-range numeric ids (FR-014) (#688)

## Open

(none)

## Document base and formal checks

- [x] T022: Resolve JSON Feed URLs against the document base (FR-018) (#760)

## See Also

- [[MOC-specs]]
