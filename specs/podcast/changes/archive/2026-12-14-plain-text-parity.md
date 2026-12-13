---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: plain-text-parity (podcast)

> [!info]
> Merged into the spec. Change set: #697, #706, #707, #714.

## ADDED

### FR-014

WHEN a feed or item holds `itunes:keywords` THE SYSTEM SHALL also add each non-empty comma-separated
term as a tag with scheme `http://www.itunes.com/` and no label, within `max_tags`, skipping a tag
already present; the iTunes `keywords` list is unchanged (#706).

**Priority**: must

### FR-015

WHEN a podcast number is not finite (`NaN`, infinity) THE SYSTEM SHALL ignore it, so results
round-trip through `serde` (#707).

**Priority**: should

## MODIFIED

### FR-001 RSS 1.0

Old:

~~~text
explicit, image, episode, season, episodeType, subtitle, summary). RSS 1.0 parses no iTunes
elements.
~~~

New:

~~~text
explicit, image, episode, season, episodeType, subtitle, summary). RSS 1.0 items read the iTunes
entry elements too, also written without a prefix ([[namespaces/spec]] FR-009); RSS 1.0 channels
parse no iTunes elements.
~~~

### Success criteria

Old:

~~~text
`test_nested_text_and_empty_values.rs`, parser unit tests and the binding tests pass.
~~~

New:

~~~text
`test_nested_text_and_empty_values.rs`, `test_706_itunes_keywords_tags.rs`, parser unit tests and the binding tests pass.
~~~

## REMOVED

(none)
