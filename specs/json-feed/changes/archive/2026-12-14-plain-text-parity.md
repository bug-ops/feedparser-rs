---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: plain-text-parity (json-feed)

> [!info]
> Merged into the spec. Change set: #683, #688, #694.

## ADDED

### FR-017

WHEN a `home_page_url`, `feed_url`, item `url`, `external_url`, `image`, `banner_image`, hub or
attachment URL has an unacceptable scheme ([[safety/spec]] FR-009) THE SYSTEM SHALL treat it as
absent: no link or enclosure is stored, and a rejected hub or attachment does not count against its
collection limit (#683).

**Priority**: must

## MODIFIED

### FR-005

Old:

~~~text
WHEN titles, descriptions and summaries are stored THE SYSTEM SHALL type them as HTML so that
sanitization applies even though the format declares them plain text.
~~~

New:

~~~text
WHEN titles, descriptions and summaries are stored THE SYSTEM SHALL type them `text/plain`, as
the format declares them, and return them verbatim: they are not sanitized and consumers must
escape them ([[safety/spec]] FR-016, #694).
~~~

### FR-014 numeric range

Old:

~~~text
"JSON Feed item id has an unsupported type" (#665). A number outside the `f64` range is a JSON parse
error (FR-015).
~~~

New:

~~~text
"JSON Feed item id has an unsupported type" (#665). A number outside the `f64` range is kept as
written too, without `bozo`, and later items are kept (#688).
~~~

### Success criteria

Old:

~~~text
`test_672_json_shape_detection.rs`, `test_675_json_id_literal.rs` | pass |
~~~

New:

~~~text
`test_672_json_shape_detection.rs`, `test_675_json_id_literal.rs`, `test_688_json_huge_id.rs` | pass |
~~~

### Open items

Old:

~~~text
- A numeric id outside the `f64` range drops its item and every later one (#688).
~~~

New:

~~~text
(removed)
~~~

## REMOVED

(none)
