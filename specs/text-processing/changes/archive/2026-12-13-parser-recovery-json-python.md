---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: parser-recovery-json-python (text-processing)

> [!info]
> Merged into the spec. Change set: #621.

## ADDED

(none)

## MODIFIED

### FR-006

Old:

~~~text
content (an xhtml block cut this way can end inside a tag).
~~~

New:

~~~text
content and prose markup; a cut markup value drops a trailing unterminated tag or reference.
~~~

### FR-010

Old:

~~~text
as an empty tag with its end tag dropped, so the sanitizer never reads `<div/>` as an opening tag
(#640).
~~~

New:

~~~text
as an empty tag with its end tag dropped, so the sanitizer never reads `<div/>` as an opening tag
(#640). Prose values with child elements are written the same way, except that their CDATA stays markup
unless the construct is declared plain text ([[core-parsing/spec]] FR-021, #621).
~~~

## REMOVED

(none)

## Deviations

(none)
