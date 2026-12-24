---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: unclosed-text-urls-batch (core-parsing)

> [!info]
> Merged into the spec. Change set: #762, #763.

## MODIFIED

### FR-023

Old:

~~~text
elements it closed because they were left open (at most 4096), elements nested beyond
`max_nesting_depth` included ([[safety/spec]] FR-013, #686). The record is bounded by that count, not
by the depth limit: when every item leaves one element open, about 2047 items are recovered. In the
second pass:
~~~

New:

~~~text
elements it closed because they were left open, elements nested beyond `max_nesting_depth` included
([[safety/spec]] FR-013, #686). The record holds at most `max_entries * 8` elements, clamped to
4096..=1048576 (80 000 at the defaults), and is bounded by that count, not by the depth limit, so
recovery follows the entry limit (#763). Items count as records: with 10 000 entries, 8 other
elements left open in every item give 8888 entries. An implied end of an element nested beyond the
depth limit carries its recorded name, so name-matched skipping counts it (#762). In the second pass:
~~~

### FR-023

Old:

~~~text
  element above it as left open; so an item inside a properly closed foreign or xhtml subtree closes
  nothing.
~~~

New:

~~~text
  element above it as left open; so an item inside a properly closed foreign or xhtml subtree closes
  nothing. Elements nested beyond the depth limit are included: all of them must be known to be left
  open, and past the record cap nothing is closed (#762).
~~~

### Section 9

Old:

~~~text
- An unclosed element past the nesting limit inside one item can hide all later items (#762).
~~~

New:

~~~text
- Past the record cap of FR-023 recovery stops, and a closed item beyond the depth limit can again
  cost earlier ones; `bozo` is set. This is a deliberate memory bound.
~~~

## REMOVED

### Section 9 (#763)

~~~text
- Past 4096 recorded left-open elements recovery stops, and a closed item beyond the depth limit can
  again cost earlier ones; `bozo` is set (#763).
~~~
