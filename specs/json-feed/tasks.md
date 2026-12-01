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

## Open

- [ ] T008: Bound extension values while reading them (#606)
- [ ] T009: Apply `max_text_length` to every copied string (#607)

## See Also

- [[MOC-specs]]
