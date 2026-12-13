---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: parser-recovery-json-python (namespaces)

> [!info]
> Merged into the spec. Change set: #621.

## ADDED

(none)

## MODIFIED

### Edge cases: child elements

Old:

~~~text
| All text kept ([[core-parsing/spec]] FR-021); other namespace values end at the first child end tag |
~~~

New:

~~~text
| Markup kept and sanitized ([[core-parsing/spec]] FR-021); other namespace values end at the first child end tag |
~~~

## REMOVED

(none)

## Deviations

(none)
