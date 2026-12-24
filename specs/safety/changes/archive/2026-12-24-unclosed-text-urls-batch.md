---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: unclosed-text-urls-batch (safety)

> [!info]
> Merged into the spec. Change set: #762, #763, #739, #768.

## MODIFIED

### FR-013

Old:

~~~text
at `max_nesting_depth` names. Of the deeper elements the outermost 4096 are kept by name, so their
end tags close their own element and the ones left open inside it are recorded
~~~

New:

~~~text
at `max_nesting_depth` names. Of the deeper elements the outermost ones are kept by name, up to
`max_entries * 8` clamped to 4096..=1048576 (the record cap of [[core-parsing/spec]] FR-023, #763), so
their end tags close their own element and the ones left open inside it are recorded
~~~

### FR-017

Old:

~~~text
WHEN a value without a declared type has no markup signal ([[text-processing/spec]] FR-012) THE
SYSTEM SHALL leave it unsanitized. Such a value is not HTML-inert and consumers must escape it.
~~~

New:

~~~text
WHEN a value without a declared type has no markup signal ([[text-processing/spec]] FR-012) THE
SYSTEM SHALL leave it unsanitized. WHEN it only looks like markup (a lookalike, same requirement)
and `sanitize_html` is true THE SYSTEM SHALL escape `&`, `<` and `>` instead of stripping (#739).
An unsanitized value is not HTML-inert and consumers must escape it.
~~~

### FR-018

Old:

~~~text
proportional to the size of the input. A field over the budget is returned as escaped plain text,
as in FR-005.
~~~

New:

~~~text
proportional to the size of the input. A field over the budget is returned as escaped plain text,
as in FR-005.

URLs resolved inside HTML ([[text-processing/spec]] FR-005) are charged to a separate budget of 16
(markup) and 256 (rescans) per byte of the value, without the floor that short fragments get.
Resolution stops at the first URL that does not fit, and it and the later ones stay as written, so a
very short value under a base of about 270 bytes or more can keep a relative link (#768). A resolved
URL replaces the written one only when it is `http` or `https`.
~~~

### Section 9

Old:

~~~text
- Some plain text is still typed HTML and sanitized ([[text-processing/spec]] section 9, #739).
~~~

New:

~~~text
- Some plain text is still typed HTML and sanitized, or typed `text/html` and escaped
  ([[text-processing/spec]] section 9).
~~~
