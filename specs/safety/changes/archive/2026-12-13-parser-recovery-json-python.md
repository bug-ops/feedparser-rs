---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: parser-recovery-json-python (safety)

> [!info]
> Merged into the spec. Change set: #621, #576, media fallback sanitization.

## ADDED

### FR-014

### FR-014

WHEN a Media RSS title or description fills an empty `entry.title` or `entry.summary` THE SYSTEM SHALL
clear the paired `*_detail`, so the value is sanitized like markup (FR-001, FR-002).

**Priority**: must

### NFR-REL-002

### NFR-REL-002

Property tests (`test_576_properties.rs`, `proptest`) check that `parse_date` never panics and
round-trips RFC 3339 and RFC 2822 timestamps, and that parsing arbitrary, truncated and spliced input
never panics and respects the limits (#576).

## MODIFIED

### FR-001

Old:

~~~text
title, subtitle and summary.
~~~

New:

~~~text
title, subtitle and summary.

The sanitizer is the only trust boundary for feed markup: a value that holds child markup
([[core-parsing/spec]] FR-021) is never typed as plain text, so it cannot bypass sanitization.
~~~

### FR-002

Old:

~~~text
### FR-002

WHEN a text construct is typed plain text, or content is `text/plain`, THE SYSTEM SHALL leave it
unchanged.
~~~

New:

~~~text
### FR-002

WHEN a text construct is typed plain text and the flat field equals its value, or content is
`text/plain`, THE SYSTEM SHALL leave it unchanged. A flat value that differs from its plain-text detail
is sanitized.
~~~

### Known discrepancies: URLs and cost

Old:

~~~text
- 6to4 `2002::/16` embedded IPv4 is not unwrapped (documented in `util/ssrf.rs`).
~~~

New:

~~~text
- 6to4 `2002::/16` embedded IPv4 is not unwrapped (documented in `util/ssrf.rs`).
- `javascript:` and `data:` URIs pass through URL fields (#683).
- Sanitization time is quadratic on text with many bare `&` (#684).
~~~

### Success criteria

Old:

~~~text
`test_641_mismatched_end_tags.rs` and `test_641_639_regressions.rs` pass;
~~~

New:

~~~text
`test_641_mismatched_end_tags.rs`, `test_641_639_regressions.rs`, `test_621_prose_markup.rs` and `test_576_properties.rs` pass;
~~~

## REMOVED

### Known discrepancies: property tests

~~~text
- No property-based tests (#576).
~~~

## Deviations

(none)
