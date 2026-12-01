---
aliases:
  - Encoding Dates and URLs
tags:
  - sdd
  - spec
  - encoding
  - date-parsing
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: Encoding, Dates, Text and URL Resolution

## 1. Overview

Turn raw bytes and strings into UTF-8 text, UTC timestamps, people and absolute URLs.

## 2. User Stories

### US-001: Non-UTF-8 and loose dates

AS A consumer I WANT legacy encodings and date formats understood SO THAT old feeds work.

## 3. Functional Requirements

### FR-001

WHEN parsing bytes THE SYSTEM SHALL choose the encoding by BOM, then the XML declaration within
the first 512 bytes, then UTF-8, using `encoding_rs` labels.

**Priority**: must

### FR-002

WHEN decoding reports errors THE SYSTEM SHALL fall back to lossy UTF-8. It currently does not
set `bozo` (#555).

**Priority**: must

### FR-003

WHEN `parse_date` receives a string THE SYSTEM SHALL try, in order: RFC 3339; RFC 2822 with
relaxed weekday; year only; year-month; asctime; the format list in `util/date.rs` (ISO, W3C,
RFC 822, US and European forms). Values without an offset are treated as UTC. Failure yields no
value, never an error.

**Priority**: must

### FR-004

WHEN an RSS person string is `email (Name)`, `Name <email>`, a bare address or a name THE SYSTEM
SHALL split it into `name` and `email`.

**Priority**: should

### FR-005

WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against `xml:base`
(Atom, RSS 1.0) or the channel `link` (RSS 2.0). JSON Feed is not resolved.

**Priority**: must

### FR-006

WHEN a text value exceeds `max_text_length` in XML content THE SYSTEM SHALL abandon the element
with an error recorded as `bozo`; JSON strings are truncated or skipped.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

No input panics date or encoding functions. Known violation: charset extraction (#540).

## 5. Data Model

`jiff::Timestamp`; `BaseUrlContext`; `Person`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Ambiguous `01/02/2024` | First matching format wins: month first |
| UTF-32 BOM | Reported but not decoded (#556) |
| HTTP `charset` differs from the document | Reported in `encoding`, not used for decoding (#541) |
| `truncate_to_length` on multi-byte text | The check counts bytes, the cut counts characters |

## 7. Success Criteria

`encoding_integration.rs`, `test_timezone_preservation.rs`, `test_jiff_date_migration.rs`,
`test_url_resolution.rs` and unit tests pass.

## 8. Agent Boundaries

### Always
- Add date formats only in `util/date.rs`, with tests.

### Ask First
- Reordering date formats (changes meaning of ambiguous input).

### Never
- Parse dates inline in a parser.

## 9. Known Discrepancies and Open Items

- `detect_encoding_with_hint` implements the HTTP-charset priority described in the module docs
  but `parse_with_options` does not call it (#541).
- "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.
- #535 benchmarks and duplicate date patterns.

## See Also

- [[MOC-specs]]
- [[http-fetching/spec]]
