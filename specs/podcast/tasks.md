---
aliases:
  - Podcast Tasks
tags:
  - sdd
  - tasks
  - podcast-namespace
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
  - "[[podcast/plan]]"
---

# Tasks: iTunes and Podcast 2.0

## Implemented

- [x] T001: iTunes metadata and promotions (FR-001 to FR-003)
- [x] T002: Podcast 2.0 channel and item elements (FR-004, FR-005, FR-009)
- [x] T003: `chat`, `podping`, `valueTimeSplit` (FR-006 to FR-008) (#437)
- [x] T004: Item-level `value` (FR-008) (#466)
- [x] T005: Binding exposure (#467, #473, #480)
- [x] T006: URI-based namespace matching, Atom and RSS 1.0 support (FR-004, FR-005, FR-010, FR-011) (#557)
- [x] T007: `integrity` from the `value` attribute without consuming siblings (FR-005, FR-010)
- [x] T008: Limit iTunes categories and keywords (FR-001)
- [x] T010: Empty and nested-markup iTunes item elements (FR-012) (#600, #604)
- [x] T011: Empty iTunes elements in RSS items and Atom entries (#619)
- [x] T013: Atom `itunes:owner`/`itunes:author` promotion as in RSS 2.0 (FR-003) (#631)
- [x] T014: `Entry.image` from `itunes:image` (FR-013) (#635)
- [x] T015: Emit every nested `itunes:category` as a tag within `max_tags` (FR-001) (#655)
- [x] T016: Process the children of a textless `itunes:category` as top-level categories, iteratively (FR-001) (#656)
- [x] T017: Pin feed-level `itunes:image` over RSS `<image>` in any order, deviation from Python (FR-003) (#657)

- [x] T012: Keep funding and soundbite text after child elements (#622)
- [x] T009: `parse_itunes_category` under the function limit (#592)
- [x] T018: One depth rule for nested `itunes:category` (FR-001) (#660)

## Plain-text parity

- [x] T019: `itunes:keywords` as tags (FR-014) (#706)
- [x] T020: Ignore non-finite podcast numbers (FR-015) (#707)

## Rejected images

- [x] T021: Keep a good image over a rejected `itunes:image` (FR-016) (#796)

## Repeated podcast URLs

- [x] T022: Keep good `podcast:chapters` and `itunes:new-feed-url` values (FR-016) (#801)

## See Also

- [[MOC-specs]]
