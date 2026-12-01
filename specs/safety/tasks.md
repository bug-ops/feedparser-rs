---
aliases:
  - Safety Tasks
tags:
  - sdd
  - tasks
  - security
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
  - "[[safety/plan]]"
---

# Tasks: Sanitization, Limits, URL Safety

## Implemented

- [x] T001: `ParserLimits` profiles (FR-006, FR-007)
- [x] T002: Wire `ParseOptions` and sanitization into all entry points (FR-001 to FR-004) (#438)
- [x] T003: HTML nesting and tag-count guard (FR-005)
- [x] T004: SSRF validation and safe resolution (FR-008, FR-009) (#436)

## Open

- [ ] T005: Enforce all collection limits (#554)
- [ ] T006: Fuzz targets (#529)

## See Also

- [[MOC-specs]]
