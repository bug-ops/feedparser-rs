---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: npm-glibc-floor-and-parser-fixes (namespaces)

> [!info]
> Merged into the spec. Change set: #596, #612.

## MODIFIED

- FR-004: GeoRSS Simple and GML geometries capped at `max_geo_points`; minimum points re-checked; W3C Geo exempt (#596).
- Edge cases: `dc:language` rows and the long line or polygon row updated (#596, #612).
- Known Discrepancies: `namespace_detection.rs` and the point-limit entries removed; T007 ticked.
