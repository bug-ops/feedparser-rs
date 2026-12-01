---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: harden-decoding-and-lints (json-feed)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

None.

## MODIFIED

### Known Discrepancies

Old:

> - Valid feeds over 1 MiB can be missed at detection (#552).

New:

> - Valid feeds over 1 MiB can be missed at detection (#552).
> - Decoding follows [[text-processing/spec]] FR-001 and FR-002: a header charset is ignored for
>   JSON bodies, but an `encoding=` text within the first 512 bytes is still honoured (#563).

## REMOVED

None.

## Deviations

None.
