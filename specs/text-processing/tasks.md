---
aliases:
  - Text Processing Tasks
tags:
  - sdd
  - tasks
  - encoding
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
  - "[[text-processing/plan]]"
---

# Tasks: Encoding, Dates, Text and URL Resolution

## Implemented

- [x] T001: BOM and declaration detection, conversion (FR-001)
- [x] T002: Multi-format date parsing (FR-003)
- [x] T003: Person parsing and base URL resolution (FR-004, FR-005)

## Open

- [ ] T004: Fix non-ASCII slicing panics (#540)
- [ ] T005: Use the HTTP charset when decoding (#541)
- [ ] T006: Set `bozo` on decoding errors (#555)
- [ ] T007: UTF-32 handling (#556)
- [ ] T008: Date benchmark and pattern cleanup (#535)

## See Also

- [[MOC-specs]]
