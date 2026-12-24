---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: url-scrub-exhaustive (safety)

> [!info]
> Merged into the spec. Change set: #722.

## MODIFIED

### FR-009

Old:

~~~text
- Not scrubbed: `ParsedFeed::href`, ids, namespaces and `json_extensions`.
~~~

New:

~~~text
- Not scrubbed: `ParsedFeed::href`, ids, namespaces, `json_extensions`, and the identifiers
  `Tag::scheme`, `MediaRating::scheme`, `MediaCredit::scheme` and `GeoLocation::srs_name`, which can
  hold any URI: consumers must not render them as links without their own check.
~~~

Added to FR-009:

~~~text
- The scrub takes every result struct apart without `..`, nested ones without a link-valued field
  included, so a new field of a known struct does not compile until classified (#722, #727). A
  field that holds a result struct is bound by name, never `_`; the compiler does not enforce this
  part.
- `Url` construction does not validate: `Url::new`, the `From` impls and deserialization accept any
  string, and its API docs say so. Results of `parse`, `parse_with_limits`,
  `parse_with_options`, `parse_str_with_options`, `parse_with_content_type`, `parse_with_base` and
  `parse_url*` are scrubbed; a value the caller builds or deserializes is not checked.
~~~

### Section 9 (open items)

Old:

~~~text
- `Url` accepts any scheme, so the allow-list depends on the post-parse pass (#722).
~~~

New:

~~~text
- Accepted non-goal of #722: `Url` accepts any scheme, so the allow-list depends on the post-parse
  pass, not on the type (FR-009). A validated URL type is left to a follow-up issue.
~~~

## Deviations

- #722 was narrowed with user approval: no validated `Url` type; behaviour and API are unchanged.
