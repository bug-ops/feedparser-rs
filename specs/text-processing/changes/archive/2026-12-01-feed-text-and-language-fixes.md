---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: feed-text-and-language-fixes (text-processing)

> [!info]
> Merged into the spec. Change set: none; records a follow-up found during #594.

## MODIFIED

### FR-006

Old:

> with an error recorded as `bozo`; JSON strings are truncated or skipped.

New:

> with an error recorded as `bozo`; JSON strings are truncated or skipped, except those listed in
> #607.

## Deviations

None.
