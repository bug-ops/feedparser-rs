---
aliases:
  - Core Parsing Tasks
tags:
  - sdd
  - tasks
  - parser
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
  - "[[core-parsing/plan]]"
---

# Tasks: Core Parsing

> [!info]
> Ticked items were verified in the code at v0.8.0 or by the change that ticked them.

## Implemented

- [x] T001: Entry points and `ParseOptions` (FR-001)
- [x] T002: Format detection and unknown-format result (FR-002, FR-003)
- [x] T003: RSS 0.9x/2.0 parser (FR-007 to FR-009)
- [x] T004: Atom 0.3/1.0 parser (FR-010, FR-011)
- [x] T005: RSS 1.0 parser (FR-012)
- [x] T006: Recovery and bozo reporting (FR-004 to FR-006, FR-015)
- [x] T007: Entry and feed size limits (FR-013, FR-014)
- [x] T008: Parse unlisted RSS versions (FR-002) (#551)
  - [x] A `version="2.01"` document yields its title and entries
- [x] T009: Fix `compat::is_valid_version` (#558)
- [x] T010: Remove `unreachable!()` re-destructuring (#544)
- [x] T012: Report Netscape-namespace RDF as `rss090` (FR-002, FR-012) (#581)
- [x] T013: `parse_str_with_options` for decoded text (FR-016) (#564)
- [x] T014: Reject oversized input before decoding (FR-014) (#577)
- [x] T015: No `max_entries` preallocation (NFR-PERF-002) (#574)
- [x] T016: Self-closing elements consume no sibling (FR-012, FR-017) (#582, #583)
- [x] T017: Keep the feed when a channel image has no URL (FR-007) (#584)
- [x] T018: Restrict `skipDays` and bound inherited authors (FR-007, FR-011)
- [x] T019: Self-closing and empty element handling (FR-018, FR-019) (#585, #586)
- [x] T020: `xml:lang` on the `<rss>` root (FR-020) (#587)
- [x] T021: `bozo` for unresolved entities in all text that is read (FR-006) (#588)
- [x] T023: Keep text after a nested child element (FR-021) (#600)
- [x] T024: Report entities in skipped elements (FR-006) (#601)
- [x] T025: `bozo` for xhtml without a `<div>` wrapper (FR-022) (#602)
- [x] T026: Empty elements in RSS 1.0 items, RSS channels and Atom entries (FR-019) (#603)
- [x] T027: Empty RSS 2.0 item namespace elements and fallbacks (FR-019) (#604)
- [x] T028: Empty `xml:lang` clears the inherited language on RSS items (FR-020) (#605)
- [x] T032: Empty elements in Atom feeds, RSS 1.0 channels, RSS channel extras and iTunes values (FR-019) (#619)
- [x] T033: Keep content around the xhtml `div` wrapper with `bozo` (FR-022) (#620)

- [x] T036: Empty elements no longer overwrite values (FR-019) (#639)
- [x] T037: Resync on mismatched end tags and truncate over-length XML text (FR-023) (#641)
- [x] T038: RSS 1.0 channel elements matched by qualified name (FR-024) (#642)
- [x] T039: `non_exhaustive` sweep, opaque error payloads, semver CI job (FR-025) (#637)
- [x] T029: RSS 1.0 `feed.language` falls back to the root `xml:lang` (FR-020) (#612)
- [x] T030: Single depth decrement for over-limit items (FR-021) (#608)
- [x] T035: Remove `ParsedFeed::check_entry_limit`, `XmlEvents`, `namespace_detection.rs` and the buffer helpers; `skip_element` takes `&mut XmlReader` (#624, #638)
- [x] T040: `<rss version="0.90">` and versionless `<rss>` report `rss` (FR-002) (#589)
- [x] T022: `parse_itunes_category` under the function limit (NFR-MNT-001) (#592)
- [x] T041: Bound Atom xhtml by depth and length while reading (FR-022) (#643)
- [x] T042: RSS 1.0 nesting overflow sets `bozo` and resynchronises instead of `Err` (FR-023) (#654)
- [x] T043: Pre-reserve `min(max_entries, data_len / 1024)` entries in all four parsers (NFR-PERF-002) (#591); partial: RSS (61.3 MB) and Atom (49.1 MB) peaks at 9000 entries stay above the pre-#574 RSS 40.6 MB, JSON Feed meets its target
- [x] T044: Keep bare `&` in text with `bozo` (FR-006) (#662)
- [x] T011: Align crate docs and Copilot instructions with detection, limits and MSRV (#559, #658)
- [x] T045: Resync after `SyntaxError`, implied-end second pass, nested `textInput` (FR-023) (#663)
- [x] T031: Remove redundant entity `bozo` plumbing (#609)
- [x] T034: Separate the text of adjacent block elements in prose fields (#621)
- [x] T046: Recover items after elements left open, including an unclosed RSS 1.0 `channel` (FR-023) (#668, #669, #670)
- [x] T047: Keep the partial item when reading ends on an XML error (FR-004) (#671)
- [x] T048: Decode attribute values and report bare `&` in them (FR-026) (#673, #680, #682)
- [x] T049: Replace the `is_empty: bool` helper parameter with `ElementForm` (#562)

## Plain-text parity

- [x] T050: Report ill-formed XML through `bozo` (FR-027) (#701)
- [x] T051: Resynchronise a damaged prolog to the feed root (FR-028) (#700)
- [x] T052: Hold a stray container end tag while items follow (FR-023) (#702)
- [x] T053: Recover items of a damaged and truncated feed; scope-aware item names (FR-023) (#685, #687)
- [x] T054: Atom elements in RSS, precedence and guid link handling (FR-029) (#696, #703)
- [x] T055: RSS authors and tag deduplication (FR-030) (#698, #706)
- [x] T056: `serde` feature for the result types (FR-031) (#707)

## Parser parity

- [x] T057: Match core names by namespace, prefixed Atom included (FR-032) (#717)
- [x] T058: Read items directly under `<rss>` (FR-033) (#718)
- [x] T059: Resynchronise past never-closed elements (FR-028) (#719)
- [x] T060: Tests for parser gaps and mutation survivors (#730)

## Open

(none)

## Backlog batch

- [x] T061: Recover left-open items past the nesting depth limit, within 4096 recorded elements (FR-023) (#686)
- [x] T062: Vectorized XML character and CDATA-end checks (NFR-PERF-003) (#747)

## Unclosed items past the depth limit

- [x] T063: Recover items after elements left open past the nesting limit (FR-023) (#762)
- [x] T064: Derive the record cap of left-open elements from `max_entries` (FR-023) (#763)

## Examples and shared image reader

- [x] T065: `parse_file` and `parse_url` examples parse their argument (FR-034) (#780)
- [x] T066: One channel `<image>` reader for RSS 1.0 and 2.0 (FR-007) (#785)

## Examples

- [x] T067: Examples run from any directory and `parse_url` prints `bozo` (FR-034) (#790, #791)
- [x] T068: Example tests reject missing or stale binaries (FR-035) (#793)

## Repeated URLs and link selection tests

- [x] T069: Keep a good URL over a later blank or rejected one in RSS and Atom ([[safety/spec]] FR-009) (#801)
- [x] T070: Table tests for Atom and RSS `atom:link` selection and the `annotation-xml` encodings (#805)

## See Also

- [[MOC-specs]]
