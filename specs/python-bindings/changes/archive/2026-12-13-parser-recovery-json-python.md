---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: parser-recovery-json-python (python-bindings)

> [!info]
> Merged into the spec. Change set: #678, #679, #674.

## ADDED

(none)

## MODIFIED

### Overview

Old:

~~~text
Python 3.10 or newer
~~~

New:

~~~text
Python 3.11 or newer
~~~

### FR-007

Old:

~~~text
return Python objects (#659).
~~~

New:

~~~text
return Python objects (#659). One `Person`, `Link` or `Enclosure` object returns the same dict on every
access, so changes to it persist on that object (#674).
~~~

### NFR-POR-001

Old:

~~~text
Package classifiers list Python 3.10 to 3.14. The maturin configuration does not enable the
deprecated
~~~

New:

~~~text
Python 3.11 to 3.15 is supported (`requires-python >= 3.11`, classifiers, CI). The crate enables PyO3
`abi3-py311`, and the release builds one `cp311-abi3` wheel per platform (#678, #679). The maturin
configuration does not enable the
deprecated
~~~

### Success criteria

Old:

~~~text
`test_acceptance_635_entry_image.py`, passes
~~~

New:

~~~text
`test_acceptance_635_entry_image.py` and `test_674_json_extensions_identity.py`, passes
~~~

### Known discrepancies

Old:

~~~text
- `parse_url` accepts no `limits`; use `parse_url_with_limits`.
~~~

New:

~~~text
- `parse_url` accepts no `limits`; use `parse_url_with_limits`.
- List and `*_detail` getters build new objects on every access, so changes made through them are lost (#690).
- Free-threaded CPython is not supported (#691).
~~~

## REMOVED

(none)

## Deviations

- The 3.15 abi3 timing cells use the per-cell minimum instead of the median of medians (team-lead).
