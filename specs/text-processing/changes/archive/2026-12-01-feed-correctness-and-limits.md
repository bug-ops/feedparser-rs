---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: feed-correctness-and-limits (text-processing)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-009**

> ### FR-009
>
> WHEN an `xml:lang` (or JSON Feed `language`) value is longer than 64 bytes THE SYSTEM SHALL treat
> it as absent, without `bozo`.
>
> **Priority**: must

## MODIFIED

### FR-001

Old:

> ### FR-001
>
> WHEN parsing bytes THE SYSTEM SHALL choose the encoding by BOM, then the HTTP `Content-Type`
> charset (only when fetched over HTTP), then the XML declaration within the first 512 bytes,
> then UTF-8, using `encoding_rs` labels. Unknown labels and labels mapping to the `replacement`
> encoding are skipped, and the header charset is ignored when the body looks like JSON (first
> byte after an optional UTF-8 BOM and ASCII whitespace is `{`). A BOM is never part of the text.
>
> **Priority**: must

New:

> ### FR-001
>
> WHEN parsing bytes THE SYSTEM SHALL first decode a document with a UTF-32LE or UTF-32BE byte
> order mark as UTF-32 (checked before the UTF-16 marks; invalid scalar values and a partial trailing
> unit become U+FFFD and set `bozo`; FR-002 fallbacks do not apply). Otherwise it SHALL choose the
> encoding by BOM, then the HTTP `Content-Type` charset (only when fetched over HTTP), then the XML
> declaration, then UTF-8, using `encoding_rs` labels. The declaration is honoured only as a
> `<?xml ... ?>` at the start of the document (ASCII whitespace may precede it) that closes within the
> first 512 bytes. Unknown labels and labels mapping to the `replacement` encoding are skipped, and
> the header charset is ignored when the body looks like JSON (first byte after an optional UTF-8 BOM
> and ASCII whitespace is `{`). A BOM is never part of the text.
>
> **Priority**: must

### FR-005

Old:

> ### FR-005
>
> WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against `xml:base`
> (Atom, RSS 1.0) or the channel `link` (RSS 2.0). JSON Feed is not resolved.
>
> **Priority**: must

New:

> ### FR-005
>
> WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against `xml:base`
> (Atom, RSS 1.0) or the channel `link` (RSS 2.0). JSON Feed is not resolved.
>
> A base whose resolved value is longer than 512 bytes is not adopted: the previous base stays in
> effect, both for resolution and in `TextConstruct.base` and `Content.base`, and relative URLs stay
> unresolved when there is none. `BaseUrlContext::update_base` and `child_with_base` behave the same
> way. `feed.link` keeps the full channel link.
>
> **Priority**: must

### Edge: UTF-32

Old:

> | UTF-32 BOM | Not decoded: UTF-32LE is read as UTF-16LE (`encoding="utf-16le"`), UTF-32BE as UTF-8; `bozo` is true and nothing is extracted (#556) |

New:

> | UTF-32 BOM | Decoded; `encoding` is `utf-32le` or `utf-32be`; `bozo` only for invalid units: "document is not valid utf-32le; invalid bytes were replaced" (or `utf-32be`) |
> | UTF-32 without a BOM | Not sniffed (#590) |
> | `encoding=` outside a leading XML declaration | Ignored |
> | Declared encoding on `parse_str_with_options` input | Ignored ([[core-parsing/spec]] FR-016) |

### Success criteria

Old:

> `test_acceptance_541_charset.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.

New:

> `test_acceptance_541_charset.rs`, `test_acceptance_detection_decoding.rs`,
> `test_acceptance_inheritance_bounds.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.

### Known #556

Old:

> - UTF-32 is not decoded (#556).

New:

> - UTF-32 without a byte order mark is not detected (#590).

## REMOVED

**Known #563**

> - `encoding=` is matched anywhere in the first 512 bytes, including in JSON bodies (#563).

## Deviations

- The UTF-32 expectations of the existing charset test changed with #556: the reported encoding is now `utf-32le` or `utf-32be`.
