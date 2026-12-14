---
tags:
  - sdd
  - delta
  - python-bindings
created: 2026-12-14
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: Python bindings (parser-parity-ci-mise)

Issues: #725, #731, #742.

## ADDED

(none)

## MODIFIED

### FR-013

Old:

> restore an equal object of the same type. The pickled state is readable only by the package version
> that wrote it (#707).

New:

> restore an equal object of the same type. The pickled state is readable only by the package version
> that wrote it (#707).
>
> The same holds for every nested result class the getters return (links, people, tags, content,
> media, iTunes, podcast and the others; 43 classes), through one restorer `_restore_nested` over a
> closed set of class kinds (#725). `Link`, `Person` and `Enclosure` carry their `json_extensions`
> dict only if it was built. An unknown kind, bad state or a dict given to a class without
> extensions raises `ValueError`.

### Success criteria

Old:

> `test_707_pickle.py`,

New:

> `test_707_pickle.py`, `test_725_nested_pickle.py`, `test_725_unregistered_pickle.py`,

## REMOVED

### Open item #725

> - The nested result classes (`Link`, `Person` and the others) cannot be pickled (#725).

### Open item #731

> - The free-threaded release wheel legs have never run (#731).
