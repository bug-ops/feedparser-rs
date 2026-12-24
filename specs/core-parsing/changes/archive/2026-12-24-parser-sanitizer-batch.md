---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: parser-sanitizer-batch (core-parsing)

> [!info]
> Merged into the spec.

## ADDED

### FR-035

WHEN `test_780_examples` or `acceptance_790_examples` runs an example binary that is missing, or
older than a source listed in its dep-info (or such a source is gone, or the dep-info is empty), THE
SYSTEM SHALL fail with the command that builds it instead of running it (#793).

**Priority**: should

## MODIFIED

### FR-034

Old:

~~~text
file or URL and exit non-zero on failure (#780). Without one the demo runs; `parse_file` resolves its
fixtures from `CARGO_MANIFEST_DIR`.
~~~

New:

~~~text
file or URL and exit non-zero on failure (#780). Without one the demo runs. The `parse_file`,
`error_handling` and `podcast_feed` examples resolve their fixtures from `CARGO_MANIFEST_DIR`, so
they run from any directory (#790), and `parse_url` prints `bozo` and its reason when set (#791).
~~~

### Data model

Old:

~~~text
| `Url`, `MimeType`, `Email` | String newtypes without validation | |
~~~

New:

~~~text
| `Url` | String newtype holding a URL with an acceptable scheme, a relative reference or `""` | [[safety/spec]] FR-009; only the scheme is checked, not SSRF protection |
| `MimeType`, `Email` | String newtypes without validation | |
~~~

### SC-003

Old:

~~~text
`test_785_shared_image.rs`, `test_785_holdout.rs` | pass |
~~~

New:

~~~text
`test_785_shared_image.rs`, `test_785_holdout.rs`, `acceptance_790_examples.rs` | pass |
~~~

### Section 9

Old:

~~~text
- The `error_handling` and `podcast_feed` examples find their fixtures only from the crate directory
  (#790), and `parse_url` does not print `bozo` (#791).
- `test_780_examples` runs the example binaries as last built, so under a test filter they can be
  missing or stale (#793).
~~~

New:

~~~text
- A repeated single-valued URL field with a rejected scheme (RSS `docs`, `comments`,
  `wfw:commentRss`, image and `textInput` URLs; Atom `icon`, `logo`, generator `uri`) replaces an
  earlier good value with `""` (#801).
- RSS channel URL fields before the channel `<link>` stay relative (#803).
- Some conditions of Atom feed and entry link selection are not pinned by a test (#805).
~~~
