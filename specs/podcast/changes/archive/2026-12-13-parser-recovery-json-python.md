---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: parser-recovery-json-python (podcast)

> [!info]
> Merged into the spec. Change set: #660, #621.

## ADDED

(none)

## MODIFIED

### FR-001

Old:

~~~text
categories at any depth, without recursion (#656).
~~~

New:

~~~text
categories at any depth, without recursion (#656). A child category (open or self-closing) deeper than
`max_nesting_depth` is skipped with its subtree and sets `bozo` ("XML nesting depth exceeds
maximum"); the data read before it and the rest of the feed are kept (#660).
~~~

### FR-012

Old:

~~~text
`subtitle` or `summary` contain child elements THE SYSTEM SHALL keep all their text
([[core-parsing/spec]] FR-021).
~~~

New:

~~~text
`subtitle` or `summary` contain child elements THE SYSTEM SHALL keep their markup, and WHEN a podcast
funding message or soundbite title does, only the text ([[core-parsing/spec]] FR-021, #622).
~~~

### Success criteria

Old:

~~~text
`test_655_itunes_category_nested.rs`,
~~~

New:

~~~text
`test_655_itunes_category_nested.rs`, `test_660_itunes_category_depth.rs`,
~~~

## REMOVED

(none)

## Deviations

(none)
