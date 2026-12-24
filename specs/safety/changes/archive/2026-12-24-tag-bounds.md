---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: tag-bounds (safety)

> [!info]
> Merged into the spec.

## MODIFIED

### FR-005

Old:

~~~text
field as escaped plain text (references decoded once, then escaped; no tag survives). Parsing
sanitization, `sanitize_html` and `strip_tags` all apply these guards, the nesting guard first.
~~~

New:

~~~text
field as escaped plain text (references decoded once, then escaped; no tag survives). Parsing
sanitization, `sanitize_html` and `strip_tags` all apply these guards, the nesting guard first.

The same fallback applies when a field has any of:

- more than 1024 attributes on one tag, duplicates included;
- more than 16 `<html>` start tags, wherever they stand in the field;
- open formatting elements weighing over 256, where one element weighs 1 plus, for each of its
  attributes, 1 + name length in bytes / 64 (integer division).

The attribute count follows every `<` or `</` before an ASCII letter as a tag, so it is never
below the count of the tags the tokenizer reads. Accepted limitation: a script or comment with
`<` followed by a letter and more than about 1024 words before the next `>` makes the whole field
escaped text.
~~~

### Section 6

Added row:

~~~text
| Script or comment with `<` before a letter and over about 1024 words before the next `>` | Whole field escaped (FR-005, accepted limitation) |
~~~

## Deviations

None. The script and comment limitation in FR-005 is accepted.
