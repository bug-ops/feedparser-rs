---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: harden-decoding-and-lints (text-processing)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

**FR-007, FR-008**

> ### FR-007
>
> WHEN a parse result is returned for a recognized or unrecognized format THE SYSTEM SHALL report
> in `encoding` the lowercase name of the encoding actually used to decode. A decoding problem sets
> `bozo`; its message is stored only if the parser left `bozo_exception` unset.
>
> **Priority**: must
>
> ### FR-008
>
> WHEN `extract_charset_from_content_type` reads a header THE SYSTEM SHALL take the first
> `;`-separated parameter after the media type whose name equals `charset` ignoring ASCII case,
> strip one pair of matching quotes and return the `encoding_rs` canonical name, or nothing if the
> parameter is absent, empty or an unknown label. Unquoted values are not cut at whitespace.
>
> **Priority**: must

## MODIFIED

### FR-001

Old:

> WHEN parsing bytes THE SYSTEM SHALL choose the encoding by BOM, then the XML declaration within
> the first 512 bytes, then UTF-8, using `encoding_rs` labels.

New:

> WHEN parsing bytes THE SYSTEM SHALL choose the encoding by BOM, then the HTTP `Content-Type`
> charset (only when fetched over HTTP), then the XML declaration within the first 512 bytes,
> then UTF-8, using `encoding_rs` labels. Unknown labels and labels mapping to the `replacement`
> encoding are skipped, and the header charset is ignored when the body looks like JSON (first
> byte after an optional UTF-8 BOM and ASCII whitespace is `{`). A BOM is never part of the text.

### FR-002

Old:

> WHEN decoding reports errors THE SYSTEM SHALL fall back to lossy UTF-8. It currently does not
> set `bozo` (#555).

New:

> WHEN the chosen label is contradicted by the bytes, or decoding with it reports errors, THE
> SYSTEM SHALL try, without any replacement characters, UTF-8 and then (for input without a BOM)
> the XML declaration encoding, unless that one maps to `replacement` or is itself contradicted.
> A label is contradicted when it is single-byte and the body is valid UTF-8 containing non-ASCII
> bytes, or it is UTF-16, there is no BOM and the body starts (after ASCII whitespace) with a
> single-byte `<`. If a fallback succeeds, `bozo` is true with
> `document declared as X was decoded as Y`. Otherwise invalid bytes are replaced with U+FFFD,
> using the chosen encoding (UTF-8 if the label was contradicted), and `bozo` is true with
> `document is not valid Y; invalid bytes were replaced`.

### NFR-REL-001

Old:

> No input panics date or encoding functions. Known violation: charset extraction (#540).

New:

> No input panics date, encoding or person-parsing functions. `clippy::string_slice` is denied
> workspace-wide.

### Edge Cases: UTF-32 and HTTP charset

Old:

> | UTF-32 BOM | Reported but not decoded (#556) |
> | HTTP `charset` differs from the document | Reported in `encoding`, not used for decoding (#541) |

New:

> | UTF-32 BOM | Not decoded: UTF-32LE is read as UTF-16LE (`encoding="utf-16le"`), UTF-32BE as UTF-8; `bozo` is true and nothing is extracted (#556) |
> | HTTP `charset` differs from the XML declaration | The header wins unless contradicted or undecodable (FR-002) |
> | UTF-8 bytes declared as a multi-byte legacy encoding (`gbk`, `shift_jis`, ...) | May decode without errors into mojibake with `bozo=false` |
> | Wrong single-byte label over bytes of another single-byte encoding | Not detectable: mojibake with `bozo=false` |

### Success Criteria

Old:

> `encoding_integration.rs`, `test_timezone_preservation.rs`, `test_jiff_date_migration.rs`,
> `test_url_resolution.rs` and unit tests pass.

New:

> `encoding_integration.rs`, `test_timezone_preservation.rs`, `test_jiff_date_migration.rs`,
> `test_url_resolution.rs`, `test_acceptance_535_date_edges.rs`, `test_acceptance_540_no_panic.rs`,
> `test_acceptance_541_charset.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.

### Known Discrepancies

Old:

> - `detect_encoding_with_hint` implements the HTTP-charset priority described in the module docs
>   but `parse_with_options` does not call it (#541).
> - "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.
> - #535 benchmarks and duplicate date patterns.

New:

> - The public `detect_encoding`, `detect_encoding_with_hint`, `convert_to_utf8` and
>   `detect_and_convert` do not apply the fallback chain of FR-002; the parser uses its own
>   crate-private decoder.
> - `encoding=` is matched anywhere in the first 512 bytes, including in JSON bodies (#563).
> - UTF-32 is not decoded (#556).
> - "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.

## REMOVED

None.

## Deviations

- `DATE_FORMATS` lost the two entries without `%.f` (`...%S%:z` and `...%SZ`), not the two `Z`
  entries that #535 names: `%.f` also matches an empty fraction, so the removed entries could
  never produce a result, while `...%S%.fZ` still accepts input that RFC 3339 parsing rejects.
  Approved by the user.
- A single-byte label over valid non-ASCII UTF-8, and a BOM-less UTF-16 label over single-byte
  markup, are rejected in favour of UTF-8 with `bozo`.
- The XML declaration is also tried, strictly, when the chosen charset fails to decode; this
  extends the planned single-candidate rule.
