---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: feed-text-and-language-fixes (podcast)

> [!info]
> Merged into the spec. Change set: none; records a follow-up found during #585.

## MODIFIED

### Known discrepancies (9)

Old:

> - `parse_itunes_category` exceeds the 100-line function limit (#592).

New:

> - `parse_itunes_category` exceeds the 100-line function limit (#592).
> - Empty `itunes:title`, `author`, `subtitle`, `summary` and `episodeType` item elements overwrite
>   earlier values, and `<itunes:author/>` can add an empty person (#604).

## Deviations

None.
