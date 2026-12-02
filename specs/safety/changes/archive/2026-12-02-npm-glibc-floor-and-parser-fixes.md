---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: npm-glibc-floor-and-parser-fixes (safety)

> [!info]
> Merged into the spec. Change set: #571, #596, #643.

## MODIFIED

- FR-006 and FR-011: `max_geo_points` (default 10000, strict 1000, permissive 100000) added to the limit table; silent drop via `cap_points`; xhtml bounded while reading (#596, #643).
- Known Discrepancies: `unsafe_code` is `forbid` in `feedparser-rs` and `feedparser-rs-py`; workspace stays `deny` (#571). T010 ticked, T017 added.

## Deviations

- #571 asked for a workspace-level `forbid`; impossible because `#[napi]` (napi-derive 3.7.2) emits `allow(unsafe_code)` (E0453). Per-crate `#![forbid(unsafe_code)]` instead, approved by the lead.
