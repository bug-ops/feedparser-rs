---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: feed-correctness-and-limits (python-bindings)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-008**

> ### FR-008
>
> WHEN a non-URL source exceeds `max_feed_size_bytes` THE SYSTEM SHALL raise `ValueError`
> ("...exceeds maximum...") before copying it: a `str` longer in code points than the limit, or any
> other sized object whose `len()` exceeds it. `str` and `bytes` are borrowed, and the core checks
> their byte length. URL strings are not subject to this check.
>
> **Priority**: must

## MODIFIED

### FR-002

Old:

> `user_agent` apply only to URLs. `parse_with_limits` also accepts `limits`.

New:

> `user_agent` apply only to URLs. `parse_with_limits` also accepts `limits`. `str` content is
> parsed as already decoded text ([[core-parsing/spec]] FR-016).

### Edge: str

Old:

> | `str` content whose XML declaration names another encoding | Its UTF-8 bytes are decoded again: possible mojibake, or correct text with `bozo=true` (#564) |

New:

> | `str` content whose XML declaration names another encoding | The label is ignored; `encoding` is `utf-8` |
> | `str` content with lone surrogates | `UnicodeEncodeError` |

### Success criteria

Old:

> `pytest` suite in `crates/feedparser-rs-py/tests/` passes in CI.

New:

> `pytest` suite in `crates/feedparser-rs-py/tests/`, including `test_acceptance_str_input.py`, passes
> in CI.

## REMOVED

**Known #564**

> - `str` input is re-decoded using the XML declaration (#564).

## Deviations

None.
