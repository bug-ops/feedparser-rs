---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: open-issue-batch (core-parsing)

> [!info]
> Merged into the spec. Change set: #801, #803, #805.

## MODIFIED

### Section 9

Old:

~~~text
- A repeated single-valued URL field with a rejected scheme (RSS `docs`, `comments`,
  `wfw:commentRss`, image and `textInput` URLs; Atom `icon`, `logo`, generator `uri`) replaces an
  earlier good value with `""` (#801).
- RSS channel URL fields before the channel `<link>` stay relative (#803).
- Some conditions of Atom feed and entry link selection are not pinned by a test (#805).
~~~

New:

~~~text
- A repeated element without a URL replaces an earlier `<textInput>`, `<source>` or `<generator>`
  with its URL (#814); blank and rejected URLs do not ([[safety/spec]] FR-009).
- An Atom `link` `href` of only spaces fills the `link` or `license` slot and hides a later good one
  (#815).
~~~
