---
aliases:
  - Namespaces Tasks
tags:
  - sdd
  - tasks
  - namespaces
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
  - "[[namespaces/plan]]"
---

# Tasks: XML Namespace Extensions

## Implemented

- [x] T001: Namespace declaration capture (FR-001)
- [x] T002: Dublin Core, Content, Syndication, Media RSS handlers (FR-002)
- [x] T003: GeoRSS, GML, W3C Geo, Creative Commons (FR-002, FR-004)
- [x] T004: Threading, Slash, WFW (FR-002)
- [x] T005: URI-based prefix resolution for Dublin Core, Media RSS and iTunes (FR-003)
- [x] T006: Apply collection limits in namespace handlers (FR-005) (#554)
- [x] T008: `bozo` for unresolved entities in RSS media elements (#588)
- [x] T009: Read coordinates inside W3C Geo wrappers (FR-006) (#600)
- [x] T010: Empty namespace elements in RSS items add nothing ([[core-parsing/spec]] FR-019) (#604)
- [x] T011: Empty namespace elements in Atom and feed metadata ([[core-parsing/spec]] FR-019) (#619)
- [x] T012: Shared iTunes and Media RSS parsing for RSS 2.0 and Atom (FR-007) (#632)
- [x] T013: RSS 1.0 channel elements by qualified name (FR-008) (#642)

- [x] T007: Count limit for GeoRSS and GML points (FR-004) (#596)

## Plain-text parity

- [x] T014: Shared item namespace dispatch for the three XML formats (FR-009) (#714, #697)
- [x] T015: RSS 1.0 `xml:base` links and prefixed RSS 0.90 channel elements (FR-010, FR-011) (#714)

## Parser parity

- [x] T016: Shared feed-level namespace dispatch (FR-012, FR-015) (#723)
- [x] T017: Resolve inline prefixes inside `media:*` and `itunes:category` (FR-013) (#724)
- [x] T018: `media:keywords` as feed tags (FR-014) (#726)

## Backlog batch

- [x] T019: One rebound-prefix rule at every position (FR-013) (#741)

## Document base and formal checks

- [x] T020: Resolve the RSS 1.0 channel link (FR-010) (#760)

## Blank licence and comment feed values

- [x] T021: Keep good `license` and `wfw:commentRss` values over blank ones (FR-015) (#801)

## See Also

- [[MOC-specs]]
