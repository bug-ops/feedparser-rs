---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: text-limits-and-release-ci (podcast)

> [!info]
> Merged into the spec. Change set: #600, #604.

## ADDED

**FR-012**

> ### FR-012
>
> WHEN iTunes elements in an RSS 2.0 item are empty THE SYSTEM SHALL follow [[core-parsing/spec]]
> FR-019 for `title`, `author`, `subtitle`, `summary` and `episodeType`. WHEN iTunes `title`,
> `subtitle` or `summary` contain child elements THE SYSTEM SHALL keep all their text
> ([[core-parsing/spec]] FR-021).
>
> **Priority**: must

## MODIFIED

### Success Criteria

Old:

> `test_itunes_category_limit.rs`, parser unit tests

New:

> `test_itunes_category_limit.rs`, `test_nested_text_and_empty_values.rs`, parser unit tests

## REMOVED

- Open item for #604.

## Deviations

None.
