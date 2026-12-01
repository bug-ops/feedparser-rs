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
- [x] T005: Enforce per-collection limits (FR-006) (#554)
- [x] T006: Fuzz targets and CI workflow (NFR-REL-001) (#529)
- [x] T007: Check the input size before decoding (#577)
- [x] T008: Fixed limits for inherited values (FR-010)
- [x] T009: Cover the fuzz crate with Dependabot and `cargo deny` (NFR-SEC-002) (#578)

## Open

- [ ] T010: Count limit for GeoRSS and GML points (#596)

## See Also

- [[MOC-specs]]
