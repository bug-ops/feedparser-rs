---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: lookalike-text-batch (ci-tooling)

> [!info]
> Merged into the spec. Change set: #778 to #785.

## MODIFIED

### FR-012

Old:

~~~text
passes if any of a few attempts is within the bound (#766).
~~~

New:

~~~text
passes if any of a few attempts is within the bound (#766).

WHEN a test asserts an absolute time bound on parsing or sanitizing THE SYSTEM SHALL measure thread
CPU time with `tests/common/thread_time.rs` (wall clock on Windows), so host load does not count
(#783). A bound on a network timeout stays on wall clock.
~~~

### section 9

Old:

~~~text
- Some tests outside `tests/common/linear.rs` keep absolute wall-clock bounds (#783).
~~~

New:

~~~text
(removed)
~~~
