---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: plain-text-parity (python-bindings)

> [!info]
> Merged into the spec. Change set: #691, #695, #707, #708, #715.

## ADDED

### FR-011

WHEN `source` has a `read` method and is not `str` or a byte buffer THE SYSTEM SHALL read it in
chunks to the end and parse the result: `bytes` chunks as bytes, `str` chunks as decoded document
text, never as a URL. A `read` that takes no size is called once. Reading stops with the oversize
`ValueError` once more than `max_feed_size_bytes` was returned; chunks of mixed or other types raise
`TypeError`; errors of `read` propagate; the object is not closed. The result of a non-blocking
stream that returns `None` is undefined (#708).

**Priority**: must

### FR-012

WHEN a `FeedParserDict`, `FeedMeta` or `Entry` is used as a mapping THE SYSTEM SHALL offer
`keys()`, `values()`, `items()`, iteration and `len` over the canonical field names whose value is
not `None`, and `key in x` true exactly when `x.get(key)` returns a value, aliases included; a
non-`str` key is not contained and raises nothing (#695).

**Priority**: must

### FR-013

WHEN a `FeedParserDict`, `FeedMeta` or `Entry` is pickled, copied or deep-copied THE SYSTEM SHALL
restore an equal object of the same type. The pickled state is readable only by the package version
that wrote it (#707).

**Priority**: should

### FR-014

WHEN the module is imported on free-threaded CPython THE SYSTEM SHALL leave the GIL disabled
(`gil_used = false`) and allow concurrent parsing (#691).

**Priority**: should

### FR-015

WHEN the Python tests run THE SYSTEM SHALL compare `feedparser_rs` with a pinned Python
`feedparser` (6.0.14) over the XML workspace fixtures and `tests/corpus`, failing on a difference
that is not listed with a reason and on a listed difference that no longer occurs (#715).

**Priority**: should

## MODIFIED

### FR-002

Old:

~~~text
or `bytes` is parsed as content; other types raise `TypeError`.
~~~

New:

~~~text
or `bytes` is parsed as content; an object with a `read` method is read (FR-011); other types raise
`TypeError`.
~~~

### FR-004

Old:

~~~text
aliases of `types/compat.rs` (for example `channel`, `items`, `guid`, `description`, `modified`,
`date`).
~~~

New:

~~~text
aliases of `types/compat.rs` (for example `channel`, `guid`, `description`, `modified`,
`date`). `d.items` is the mapping method (FR-012); the entries are `d.entries` or `d["items"]`
(breaking, #695).
~~~

### FR-008

Old:

~~~text
before copying it: a `str` longer in code points than the limit, or any
other sized object whose `len()` exceeds it.
~~~

New:

~~~text
before copying it: a `str` longer in code points than the limit, or any
other sized object whose `len()` exceeds it. The message does not state the actual size.
~~~

### NFR-POR-001

Old:

~~~text
`abi3-py311`, and the release builds one `cp311-abi3` wheel per platform (#678, #679).
~~~

New:

~~~text
`abi3-py311`, and the release builds one `cp311-abi3` wheel per platform (#678, #679), plus
version-specific `cp314t` and `cp315t` wheels for free-threaded CPython, which cannot load the
stable ABI wheel (#691). CI tests 3.14t and 3.15t on Linux.
~~~

### Success criteria

Old:

~~~text
and `test_674_json_extensions_identity.py`, passes
in CI.
~~~

New:

~~~text
and `test_674_json_extensions_identity.py`, `test_691_free_threaded.py`, `test_695_contains_iter.py`,
`test_707_pickle.py`, `test_708_file_like.py` and `test_715_differential.py`, passes
in CI.
~~~

### Open items

Old:

~~~text
- Free-threaded CPython is not supported (#691).
~~~

New:

~~~text
- The nested result classes (`Link`, `Person` and the others) cannot be pickled (#725).
- The free-threaded release wheel legs have never run (#731).
~~~

## REMOVED

(none)
