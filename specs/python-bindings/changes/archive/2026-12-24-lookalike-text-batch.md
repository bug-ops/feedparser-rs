---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: lookalike-text-batch (python-bindings)

> [!info]
> Merged into the spec. Change set: #778 to #785.

## MODIFIED

### FR-007

Old:

~~~text
access, so changes to it persist on that object (#674).
~~~

New:

~~~text
access, so changes to it persist on that object (#674). `copy.copy` of the object shares that dict,
whether it was read before the copy or not; `deepcopy` gives an independent one (#781).
~~~

### FR-010

Old:

~~~text
holds), which makes `PyImage` unhashable. `keys()` lists `image` only when the entry has one (#635).
~~~

New:

~~~text
holds), which makes `PyImage` unhashable. `keys()` lists `image` only when the entry has one (#635).

`links` is a key of an image in `[]`, `in`, `get`, `keys()`, `values()` and `items()`, holding the
cached objects of `image.links` (FR-016); `__eq__` ignores it. So `dict(image)` holds `Link` objects,
which `json.dumps` cannot serialize (#782).
~~~

### section 9

Old:

~~~text
- `copy.copy` of a `Link`, `Person` or `Enclosure` shares `json_extensions` only if it was read
  before the copy (#781).
- `image["links"]` and `"links" in image` do not work, unlike `image.links` (#782).
~~~

New:

~~~text
(removed)
~~~
