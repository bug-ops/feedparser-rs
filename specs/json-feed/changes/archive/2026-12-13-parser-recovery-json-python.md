---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: parser-recovery-json-python (json-feed)

> [!info]
> Merged into the spec. Change set: #672, #675.

## ADDED

### FR-016

### FR-016

WHEN a document recognized as JSON Feed has no `version` member, or it is `null`, THE SYSTEM SHALL
return `Ok` with version unknown, `bozo` and "Missing version field"; when the member is present and
not a string the reason is "JSON Feed version is not a string"; an unknown string gives the
unknown-version reason. The parsed data is kept in every case.

**Priority**: must

## MODIFIED

### FR-009

Old:

~~~text
### FR-009

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL scan it, without building a
document tree and without a size cap of its own, for the top-level `version` key. The last value
read before the scan ends or meets its first syntax error decides: `https://jsonfeed.org/version/1`
gives `json10`, `https://jsonfeed.org/version/1.1` gives `json11`; no value, a non-string value or
any other string gives an unknown format. Escaped spellings of the key and URL match. Detection does
not validate: trailing or malformed content does not change the result, and the parser reports it
with `bozo` (FR-001).
~~~

New:

~~~text
### FR-009

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL scan it, without building a
document tree and without a size cap of its own, for the top-level members `version`, `feed_url`,
`items`, `title` and `home_page_url`, keeping what was read before the first syntax error.

- `version` `https://jsonfeed.org/version/1` gives `json10`, `https://jsonfeed.org/version/1.1` gives
  `json11` (last occurrence wins; escaped spellings match).
- Without such a `version` the document is a JSON Feed of unknown version when it has `feed_url`, or
  `items` together with `title` or `home_page_url` (#672).
- Anything else is an unrecognized format; a generic `items` member alone is not enough.

`detect_format` returns the empty string for every input without a known version. Detection does not
validate: trailing or malformed content does not change the result, and the parser reports it with
`bozo` (FR-001).
~~~

### FR-014

Old:

~~~text
### FR-014

WHEN an item `id` is a string THE SYSTEM SHALL keep it. WHEN it is an i64, u64 or finite f64 THE
SYSTEM SHALL stringify it. WHEN it is `null`, or a string over `max_text_length`, THE SYSTEM SHALL
read it as absent without `bozo`. WHEN it is a bool, array or object, or a number that loses
digits (non-finite, or an integral f64 of magnitude at least 2^53, including `1e22`) THE SYSTEM
SHALL set `id` to `None` and `bozo` with "JSON Feed item id has an unsupported type" (#665).
~~~

New:

~~~text
### FR-014

WHEN an item `id` is a string THE SYSTEM SHALL keep it. WHEN it is a number THE SYSTEM SHALL keep its
literal text as written (`1e15`, `1.10`, integers beyond `u64`), without `bozo` (#675). WHEN it is
`null`, or a string or number literal over `max_text_length`, THE SYSTEM SHALL read it as absent without
`bozo`. WHEN it is a bool, array or object THE SYSTEM SHALL set `id` to `None` and `bozo` with
"JSON Feed item id has an unsupported type" (#665). A number outside the `f64` range is a JSON parse
error (FR-015).
~~~

### FR-015

Old:

~~~text
apply the limits (#664). FR-001 holds only when nothing was read.
~~~

New:

~~~text
apply the limits (#664). Through `parse` this needs the document to be recognized from the members
read before the damage (FR-009). FR-001 holds only when nothing was read.
~~~

### Edge cases: id null

Old:

~~~text
| `id` or `url` over `max_text_length` | Field absent, item kept (FR-012) |
~~~

New:

~~~text
| `id` or `url` over `max_text_length` | Field absent, item kept (FR-012) |
| Numeric `id` | Kept as written (FR-014) |
| `{"items": []}` without `version`, `title` or `home_page_url` | Unrecognized format |
| `{"feed_url": "u"}` | JSON Feed of unknown version, `bozo` (FR-016) |
~~~

### Edge cases: id type

Old:

~~~text
| `id` is bool, array, object or a lossy number | `id` None, `bozo` (FR-014) |
~~~

New:

~~~text
| `id` is bool, array or object | `id` None, `bozo` (FR-014) |
~~~

### SC-002

Old:

~~~text
`test_664_json_truncated.rs`, `test_665_json_numeric_id.rs` | pass |
~~~

New:

~~~text
`test_664_json_truncated.rs`, `test_665_json_numeric_id.rs`, `test_672_json_shape_detection.rs`, `test_675_json_id_literal.rs` | pass |
~~~

### Known discrepancies

Old:

~~~text
- An integral float id of magnitude at least 2^53 written as a float (for example `1e22`) is treated as lossy; approved by the user via team-lead (#665).
~~~

New:

~~~text
- A numeric id outside the `f64` range drops its item and every later one (#688).
~~~

## REMOVED

(none)

## Deviations

(none)
