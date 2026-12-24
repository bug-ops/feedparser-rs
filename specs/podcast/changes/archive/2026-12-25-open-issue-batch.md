---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: open-issue-batch (podcast)

> [!info]
> Merged into the spec. Change set: #801.

## MODIFIED

### FR-016

Old:

~~~text
### FR-016

WHEN an `itunes:image` `href` has a scheme that is not acceptable ([[safety/spec]] FR-009) THE
SYSTEM SHALL NOT let it replace an acceptable one already stored, at feed and item level, and the
feed-level promotion (FR-003) SHALL NOT replace an acceptable, non-empty `image` URL with it (#796).
A lone rejected `href` still gives `""` in `itunes.image` and, when the feed has no other image,
in `image`.

**Priority**: must
~~~

New:

~~~text
### FR-016

WHEN an `itunes:image` `href` has a scheme that is not acceptable ([[safety/spec]] FR-009) THE
SYSTEM SHALL NOT let it replace an acceptable one already stored, at feed and item level, and the
feed-level promotion (FR-003) SHALL NOT replace an acceptable, non-empty `image` URL with it (#796).
A lone rejected `href` still gives `""` in `itunes.image` and, when the feed has no other image,
in `image`. A blank
or rejected `podcast:chapters` `url` or `itunes:new-feed-url` likewise never replaces a good one
([[safety/spec]] FR-009, #801).

**Priority**: must
~~~

## REMOVED

### Section 9

~~~text
- A repeated `itunes:new-feed-url` with a rejected scheme replaces a good value with `""` (#801).
~~~
