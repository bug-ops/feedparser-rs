---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[node-bindings/spec]]"
---

# Delta: feed-correctness-and-limits (node-bindings)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

None.

## MODIFIED

### FR-002

Old:

> fetched only by `parseUrl*`.

New:

> fetched only by `parseUrl*`. A `string` is parsed as already decoded text
> ([[core-parsing/spec]] FR-016).

### FR-004

Old:

> ### FR-004
>
> WHEN input is larger than `maxSize` THE SYSTEM SHALL throw before copying it.
>
> **Priority**: must

New:

> ### FR-004
>
> WHEN input is larger than `maxSize` THE SYSTEM SHALL throw before copying it. In
> `parseUrlWithOptions`, `maxSize` bounds the download ([[http-fetching/spec]] FR-007).
>
> **Priority**: must

### Edge: string

Old:

> | `string` content whose XML declaration names another encoding | Its UTF-8 bytes are decoded again: possible mojibake, or correct text with `bozo=true` (#564) |
> | `maxSize` with `parseUrlWithOptions` | Applied after download (#553) |

New:

> | `string` content whose XML declaration names another encoding | The label is ignored; `encoding` is `utf-8` |
> | `maxSize` with `parseUrlWithOptions` | The download fails once the body exceeds it |

### Success criteria

Old:

> `node --test` suites in `__test__/` pass in CI;

New:

> `node --test` suites in `__test__/` (including `str-input.spec.mjs`) pass in CI;

## REMOVED

**Known #564**

> - `string` input is re-decoded using the XML declaration (#564).

## Deviations

None.
