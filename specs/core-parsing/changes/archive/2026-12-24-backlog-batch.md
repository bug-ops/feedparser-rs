---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: backlog-batch (core-parsing)

> [!info]
> Merged into the spec. Change set: #686, #747.

## ADDED

### NFR-PERF-003

The per-text-event well-formedness checks (disallowed XML characters and `]]>`) SHALL be written so
that they vectorize, with the same results as a character-by-character scan (#747).

## MODIFIED

### FR-023

Old:

~~~text
elements it closed because they were left open (at most 4096). In the second pass:
~~~

New:

~~~text
elements it closed because they were left open (at most 4096), elements nested beyond
`max_nesting_depth` included ([[safety/spec]] FR-013, #686). The record is bounded by that count, not
by the depth limit: when every item leaves one element open, about 2047 items are recovered. In the
second pass:
~~~

### Section 9

Old:

~~~text
- Recovery stops at about half of `max_nesting_depth` items when every item leaves an element open (#686).
~~~

New:

~~~text
- Past 4096 recorded left-open elements recovery stops, and a closed item beyond the depth limit can
  again cost earlier ones; `bozo` is set (#763).
- An unclosed element past the nesting limit inside one item can hide all later items (#762).
~~~

## Deviations

- #686 recovery is bounded by 4096 recorded left-open elements (memory bound), not unbounded.
