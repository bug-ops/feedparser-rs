---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: backlog-batch (python-bindings)

> [!info]
> Merged into the spec. Change set: #690.

## ADDED

### FR-016

WHEN `links`, `authors`, `contributors`, `enclosures` or a `*_detail` object of one `Entry` or
`FeedMeta` is read THE SYSTEM SHALL build the objects on first access and return the same ones
afterwards (a list getter returns a new list of them), so changes persist on that parent and survive
pickle and `deepcopy`; `copy.copy` shares them (#690). `*_detail` text and generator objects are
immutable and are rebuilt after unpickling.

**Priority**: should

## MODIFIED

### Section 9

Old:

~~~text
- List and `*_detail` getters build new objects on every access, so changes made through them are lost (#690).
~~~

New:

~~~text
- `where`, `in-reply-to`, `media_rating` and the `source` and `image` link getters still build new
  objects on every access, so changes made through them are lost (#764).
~~~

## Deviations

- #690 names only list and `*_detail` getters; the remaining getters are tracked in #764.
