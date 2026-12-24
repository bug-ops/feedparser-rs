---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: backlog-batch (safety)

> [!info]
> Merged into the spec. Change set: #686, #727, #728, #740, #711, sanitizer hardening, `ammonia` 4.2.7.

## ADDED

### FR-018

WHEN sanitizing a single field THE SYSTEM SHALL keep the generated output and the work spent on it
proportional to the size of the input. A field over the budget is returned as escaped plain text,
as in FR-005.

**Priority**: must

### FR-009 (URL scrub coverage)

The scrub takes the cloud, podcast chat and location types apart without `..`, like every other
result type, so a new field does not compile until classified (#727).

## MODIFIED

### FR-004

Old:

~~~text
URL attribute, `cite` included (`ammonia` 4.2.6 or newer, #709), and add
~~~

New:

~~~text
URL attribute, `cite` included (`ammonia` 4.2.7 or newer, #709), and add
~~~

### FR-005

Old:

~~~text
the budget the output is byte-identical to sanitizing without the guard, so sanitization is linear
in the input (#684).
~~~

New:

~~~text
the budgets of this requirement and FR-018 the output is byte-identical to sanitizing without the
guards (#684).
~~~

### FR-013

Old:

~~~text
at `max_nesting_depth` names; deeper elements are counted without their names and any end tag
closes one of them. The enclosing item and later items are kept (#641).
~~~

New:

~~~text
at `max_nesting_depth` names. Of the deeper elements the outermost 4096 are kept by name, so their
end tags close their own element and the ones left open inside it are recorded
([[core-parsing/spec]] FR-023); a stray end tag there is dropped. Elements beyond that are counted
without names, and an end tag that matches no tracked element closes one of them. The enclosing item
and later items are kept (#641, #686).
~~~

### NFR-REL-001

Old:

~~~text
`parse_with_limits` (strict), `detect_format`, `date_parsing`, `sanitize` and `encoding`
(decoding with an HTTP hint). 
~~~

New:

~~~text
`parse_with_limits` (strict), `detect_format`, `date_parsing`, `sanitize` and `encoding`
(decoding with an HTTP hint). Every target has committed seeds in `fuzz/seeds/<target>/`; all but
`date_parsing` also read the two test fixture directories (#711). 
~~~

## REMOVED

- Open items of section 9 for #727 (closed) and #728 (the reported difference does not occur with the pinned dependency; a test fails if it starts to).

## Deviations

- Sanitizer hardening and the `ammonia` 4.2.7 bump were added to the batch with user approval.
