---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: harden-decoding-and-lints (core-parsing)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

None.

## MODIFIED

### FR-001

Old:

> WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL detect the
> encoding, convert to UTF-8, detect the format, run the matching parser, record the lowercase
> encoding label and, if `sanitize_html` is set, sanitize the result.

New:

> WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL decode to
> UTF-8 ([[text-processing/spec]] FR-001, FR-002), detect the format, run the matching parser,
> record the lowercase name of the encoding used, set `bozo` on a decoding problem and, if
> `sanitize_html` is set, sanitize the result.

### NFR-REL-001

Old:

> No feed input may cause a panic. Known violation outside the parsers: #540.

New:

> No feed input may cause a panic. `clippy::string_slice` and `clippy::unreachable` are denied
> workspace-wide.

### Edge Cases: decoding

Old:

> | Nesting beyond `max_nesting_depth` |

New:

> | Bytes invalid in, or contradicting, the declared encoding | Data extracted where possible, `bozo` set ([[text-processing/spec]] FR-002) |
> | Nesting beyond `max_nesting_depth` |

### Known Discrepancies

Old:

> - #551 unlisted RSS versions; #558 `compat::is_valid_version`; #544 `unreachable!()` use.

New:

> - #551 unlisted RSS versions; #558 `compat::is_valid_version`.
> - The element form is passed to parser helpers as `is_empty: bool` (#562).
> - Every parse reserves capacity for `max_entries` entries (#574).
> - Input is decoded before the `max_feed_size_bytes` check (#577).

## REMOVED

None.

## Deviations

None.
