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
- [x] T004: Fix non-ASCII slicing panics (NFR-REL-001) (#540)
- [x] T005: Use the HTTP charset when decoding (FR-001, FR-007, FR-008) (#541)
- [x] T006: Set `bozo` on decoding errors (FR-002) (#555)
- [x] T007: UTF-32 handling (FR-001) (#556)
- [x] T008: Date benchmark and pattern cleanup (#535)
- [x] T009: Read the label only from a real XML declaration (FR-001) (#563)
- [x] T010: Bound base URL and language length (FR-005, FR-009)
- [x] T012: Byte-accurate `truncate_to_length` (FR-006) (#618)

- [x] T013: Truncate over-length XML text instead of dropping the field (FR-006)
- [x] T014: Keep CDATA and self-closed elements in xhtml content (FR-010) (#640)

- [x] T011: Sniff UTF-32 without a byte order mark (FR-001) (#590)

## Plain-text parity

- [x] T015: Type untyped values by their content (FR-011) (#694)
- [x] T016: Accept a colon offset after a space (FR-003) (#699)
- [x] T017: BOM-less UTF-16 and the Mac Roman aliases (FR-001) (#704)

## Parser parity

- [x] T018: Keep plain text with angle brackets (FR-011, FR-012) (#716)

## Open

(none)

## Backlog batch

- [x] T019: Basic ISO 8601, ordinal and `Sept` dates, with tests for mutation survivors (FR-003) (#705, #740)

## Document base and formal checks

- [x] T020: Resolve RSS and Atom links against the document base and `xml:base`, adopting only safe bases (FR-005) (#760)

## Lookalike text and remaining relative URLs

- [x] T021: Three-way markup signal (FR-011, FR-012) (#739)
- [x] T022: Resolve the remaining URL fields, embedded HTML URLs and Atom `<source>`; `xml:base` of child elements (FR-005) (#768)

## Lookalike text and value bases

- [x] T023: Record the type origin per `TextConstruct`; a closed `<...>` with `=` is markup only in the shape of a tag (FR-012) (#778)
- [x] T024: Base per HTML value and `xml:base` of the XHTML wrapper `<div>` (FR-005) (#779)

## Inner and late bases

- [x] T025: Apply `xml:base` inside XHTML values (FR-005) (#788)
- [x] T026: Resolve RSS items that precede the channel `<link>` (FR-005) (#789)

## Undeclared values and channel URLs

- [x] T027: Apply inner `xml:base` in values of undeclared type (FR-005) (#802)
- [x] T028: Resolve RSS channel URLs that precede the channel `<link>` (FR-005) (#803)

## See Also

- [[MOC-specs]]
