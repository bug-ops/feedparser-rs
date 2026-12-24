---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: parser-sanitizer-batch (podcast)

> [!info]
> Merged into the spec.

## ADDED

### FR-016

WHEN an `itunes:image` `href` has a scheme that is not acceptable ([[safety/spec]] FR-009) THE
SYSTEM SHALL NOT let it replace an acceptable one already stored, at feed and item level, and the
feed-level promotion (FR-003) SHALL NOT replace an acceptable, non-empty `image` URL with it (#796).
A lone rejected `href` still gives `""` in `itunes.image` and, when the feed has no other image,
in `image`.

**Priority**: must

## MODIFIED

### Edge cases

Old:

~~~text
| `itunes:category` without `text` | Adds no tag; its nested categories are processed as top-level (FR-001) |
~~~

New:

~~~text
| `itunes:category` without `text` | Adds no tag; its nested categories are processed as top-level (FR-001) |
| RSS `<image>` with a good URL and a `javascript:` `itunes:image`, in either order | `image` keeps the good URL (FR-016) |
~~~

### Success criteria

Old:

~~~text
`test_706_itunes_keywords_tags.rs`, parser unit tests
~~~

New:

~~~text
`test_706_itunes_keywords_tags.rs`, `acceptance_796_bad_image.rs`, `acceptance_796_bad_image_holdout.rs`, parser unit tests
~~~

### Section 9

Old:

~~~text
- Podcast text fields are not HTML-sanitized (see [[safety/spec]]).
~~~

New:

~~~text
- Podcast text fields are not HTML-sanitized (see [[safety/spec]]).
- A repeated `itunes:new-feed-url` with a rejected scheme replaces a good value with `""` (#801).
~~~
