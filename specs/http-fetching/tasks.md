---
aliases:
  - HTTP Fetching Tasks
tags:
  - sdd
  - tasks
  - http
created: 2026-12-01
status: permanent
related:
  - "[[http-fetching/spec]]"
  - "[[http-fetching/plan]]"
---

# Tasks: HTTP Fetching

## Implemented

- [x] T001: Client, conditional GET, response metadata (FR-001 to FR-003, FR-006)
- [x] T002: Redirect and DNS rebinding protection (FR-004, FR-005) (#436)

## Open

- [ ] T003: Bound the response body (#553)
- [ ] T004: Fix header value slicing panic (#540)
- [ ] T005: Use the header charset for decoding (#541)

## See Also

- [[MOC-specs]]
