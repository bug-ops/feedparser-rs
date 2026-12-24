---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: unclosed-text-urls-batch (python-bindings)

> [!info]
> Merged into the spec. Change set: #764.

## MODIFIED

### FR-016

Old:

~~~text
WHEN `links`, `authors`, `contributors`, `enclosures` or a `*_detail` object of one `Entry` or
`FeedMeta` is read THE SYSTEM SHALL build the objects on first access and return the same ones
afterwards (a list getter returns a new list of them), so changes persist on that parent and survive
pickle and `deepcopy`; `copy.copy` shares them (#690). `*_detail` text and generator objects are
immutable and are rebuilt after unpickling.
~~~

New:

~~~text
WHEN `links`, `authors`, `contributors`, `enclosures`, `source`, `image`, `where`,
`thr_in-reply-to`, `media_rating` or a `*_detail` object of one `Entry` or `FeedMeta`, or the `links`
of a `Source` or `Image`, is read, as an attribute or by key, THE SYSTEM SHALL build the object on
first access and return the same one afterwards (a list getter returns a new list of them), so
changes persist on that parent and survive pickle and `deepcopy`; `copy.copy` of an `Entry`,
`FeedMeta`, `Source` or `Image` shares them, whether read before or not (#690, #764). Immutable
objects (`*_detail` text, generator, `media_rating`) are rebuilt after unpickling. The pickle format
of results, feeds, entries, sources and images changed with #764: such pickles of 0.8.0 do not load.
~~~

### Section 7

Old:

~~~text
`test_708_file_like.py`, `test_690_cached_children.py` and `test_715_differential.py`, passes
~~~

New:

~~~text
`test_708_file_like.py`, `test_690_cached_children.py`, `test_764_cached_getters.py`,
`test_764_holdout.py` and `test_715_differential.py`, passes
~~~

### Section 9

Old:

~~~text
- `where`, `in-reply-to`, `media_rating` and the `source` and `image` link getters still build new
  objects on every access, so changes made through them are lost (#764).
~~~

New:

~~~text
- `copy.copy` of a `Link`, `Person` or `Enclosure` shares `json_extensions` only if it was read
  before the copy (#781).
- `image["links"]` and `"links" in image` do not work, unlike `image.links` (#782).
~~~
