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
- [x] T004: Fix header value slicing panic (FR-006) (#540)
- [x] T005: Use the header charset for decoding (FR-002) (#541)
- [x] T003: Bound the response body (FR-007, NFR-SEC-002) (#553)
- [x] T006: Typed `FetchError` replaces `FeedError::Http` (FR-003, FR-007, FR-008) (#634)
- [x] T007: Truncate the user agent at 512 bytes; `parse_url` example requires `http` (FR-006) (#645, #569)
- [x] T008: Prefer post-quantum hybrid key exchange (#681)

## Document base and formal checks

- [x] T009: Compute the document base of a fetched feed (FR-009) (#760)

## See Also

- [[MOC-specs]]
