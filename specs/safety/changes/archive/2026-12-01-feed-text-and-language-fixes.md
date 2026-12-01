---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: feed-text-and-language-fixes (safety)

> [!info]
> Merged into the spec. Change set: none; records follow-ups found during #594.

## MODIFIED

### Known discrepancies (9)

Old:

> - GeoRSS and GML line and polygon points have no count limit (#596).

New:

> - GeoRSS and GML line and polygon points have no count limit (#596).
> - The JSON Feed parser does not apply `max_text_length` to every copied string (#607) and reads
>   extension values in full before capping them (#606).

## Deviations

None.
