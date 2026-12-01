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

WHEN parsing bytes THE SYSTEM SHALL choose the encoding by BOM, then the HTTP `Content-Type`
charset (only when fetched over HTTP), then the XML declaration within the first 512 bytes,
then UTF-8, using `encoding_rs` labels. Unknown labels and labels mapping to the `replacement`
encoding are skipped, and the header charset is ignored when the body looks like JSON (first
byte after an optional UTF-8 BOM and ASCII whitespace is `{`). A BOM is never part of the text.

**Priority**: must

### FR-002

WHEN the chosen label is contradicted by the bytes, or decoding with it reports errors, THE
SYSTEM SHALL try, without any replacement characters, UTF-8 and then (for input without a BOM)
the XML declaration encoding, unless that one maps to `replacement` or is itself contradicted.
A label is contradicted when it is single-byte and the body is valid UTF-8 containing non-ASCII
bytes, or it is UTF-16, there is no BOM and the body starts (after ASCII whitespace) with a
single-byte `<`. If a fallback succeeds, `bozo` is true with
`document declared as X was decoded as Y`. Otherwise invalid bytes are replaced with U+FFFD,
using the chosen encoding (UTF-8 if the label was contradicted), and `bozo` is true with
`document is not valid Y; invalid bytes were replaced`.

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

### FR-007

WHEN a parse result is returned for a recognized or unrecognized format THE SYSTEM SHALL report
in `encoding` the lowercase name of the encoding actually used to decode. A decoding problem sets
`bozo`; its message is stored only if the parser left `bozo_exception` unset.

**Priority**: must

### FR-008

WHEN `extract_charset_from_content_type` reads a header THE SYSTEM SHALL take the first
`;`-separated parameter after the media type whose name equals `charset` ignoring ASCII case,
strip one pair of matching quotes and return the `encoding_rs` canonical name, or nothing if the
parameter is absent, empty or an unknown label. Unquoted values are not cut at whitespace.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

No input panics date, encoding or person-parsing functions. `clippy::string_slice` is denied
workspace-wide.

## 5. Data Model

`jiff::Timestamp`; `BaseUrlContext`; `Person`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Ambiguous `01/02/2024` | First matching format wins: month first |
| UTF-32 BOM | Not decoded: UTF-32LE is read as UTF-16LE (`encoding="utf-16le"`), UTF-32BE as UTF-8; `bozo` is true and nothing is extracted (#556) |
| HTTP `charset` differs from the XML declaration | The header wins unless contradicted or undecodable (FR-002) |
| UTF-8 bytes declared as a multi-byte legacy encoding (`gbk`, `shift_jis`, ...) | May decode without errors into mojibake with `bozo=false` |
| Wrong single-byte label over bytes of another single-byte encoding | Not detectable: mojibake with `bozo=false` |
| `truncate_to_length` on multi-byte text | The check counts bytes, the cut counts characters |

## 7. Success Criteria

`encoding_integration.rs`, `test_timezone_preservation.rs`, `test_jiff_date_migration.rs`,
`test_url_resolution.rs`, `test_acceptance_535_date_edges.rs`, `test_acceptance_540_no_panic.rs`,
`test_acceptance_541_charset.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.

## 8. Agent Boundaries

### Always
- Add date formats only in `util/date.rs`, with tests.

### Ask First
- Reordering date formats (changes meaning of ambiguous input).

### Never
- Parse dates inline in a parser.

## 9. Known Discrepancies and Open Items

- The public `detect_encoding`, `detect_encoding_with_hint`, `convert_to_utf8` and
  `detect_and_convert` do not apply the fallback chain of FR-002; the parser uses its own
  crate-private decoder.
- `encoding=` is matched anywhere in the first 512 bytes, including in JSON bodies (#563).
- UTF-32 is not decoded (#556).
- "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.

## See Also

- [[MOC-specs]]
- [[http-fetching/spec]]
