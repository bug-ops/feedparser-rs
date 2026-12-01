---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: text-limits-and-release-ci (text-processing)

> [!info]
> Merged into the spec. Change set: #607.

## ADDED

None.

## MODIFIED

### FR-006

Old:

> ### FR-006
>
> WHEN a text value exceeds `max_text_length` in XML content THE SYSTEM SHALL abandon the element
> with an error recorded as `bozo`; JSON strings are truncated or skipped, except those listed in
> #607.
>
> **Priority**: must

New:

> ### FR-006
>
> WHEN a text value exceeds `max_text_length` in XML content THE SYSTEM SHALL abandon the element
> with an error recorded as `bozo`; JSON strings are truncated or dropped without `bozo` as
> [[json-feed/spec]] FR-012 describes.
>
> **Priority**: must

### Edge cases (6)

Old:

> | `truncate_to_length` on multi-byte text | The check counts bytes, the cut counts characters |

New:

> | `truncate_to_length` on multi-byte text | The check counts bytes, the cut counts characters, so the result can exceed the byte limit (#618) |

## REMOVED

None.

## Deviations

None.
