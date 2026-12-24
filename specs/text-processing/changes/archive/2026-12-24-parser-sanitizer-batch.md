---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: parser-sanitizer-batch (text-processing)

> [!info]
> Merged into the spec.

## MODIFIED

### FR-005 (inner xml:base)

Old:

~~~text
and `rights` inside `<source>` declared `xhtml`. It is ignored when the `<div>` is not a wrapper, and
an `xml:base` on elements below it is not applied (#788).
~~~

New:

~~~text
and `rights` inside `<source>` declared `xhtml`. It is ignored when the `<div>` is not a wrapper.

In a value typed XHTML, an Atom `xhtml` construct or an RSS `description` with child markup
included, an `xml:base` on an element inside it applies to the links of that element and its
descendants (#788): `href`, `src`, and `cite` on `blockquote` and `q`. Nested bases combine, later
siblings use the outer base, a void element's base applies to itself, and an absolute inner base
works without an outer one. A base is adopted by the rule below, so an unsafe or oversized one is
ignored. Attribute values are decoded, resolved and written escaped in double quotes. The budget and
bounds are those of [[safety/spec]] FR-018. Output is verbatim when sanitizing or link resolution is
off.
~~~

### FR-005 (late channel link)

Old:

~~~text
The document base exists only for fetched feeds
~~~

New:

~~~text
WHEN an RSS 2.0 feed without a document base has items before the channel `<link>` THE SYSTEM
SHALL resolve them against that link as if it preceded them, an item's own `xml:base` still winning
(#789). It does so by repeating the kept parse pass once with the link as the base of items only, so
a document takes at most three passes. RSS 1.0 and Atom take no extra pass. Channel fields before
the link stay as written (#803).

The document base exists only for fetched feeds
~~~

### Section 9 (lookalike residual)

Old:

~~~text
`<int N=3>` still lose text (for `<int>` also the text after it, #787).
~~~

New:

~~~text
`<int N=3>` still lose the bracketed text.
~~~

### Section 9 (not resolved)

Old:

~~~text
- Not resolved: podcast URLs; embedded links under an `xml:base` below the XHTML wrapper `<div>`
  (#788); links of RSS items that precede the channel `<link>` (#789).
~~~

New:

~~~text
- Not resolved: podcast URLs; embedded links under an inner `xml:base` in fields without a type, such
  as `itunes:summary`, `dc:rights` and `media:description`, where they resolve against the outer
  base (#802), and inside `CDATA` sections; RSS channel `docs`, image and `textInput` URLs that
  precede the channel `<link>` (#803).
~~~

### Success criteria

Old:

~~~text
`test_779_value_base.rs`, `test_779_holdout.rs`,
~~~

New:

~~~text
`test_779_value_base.rs`, `test_779_holdout.rs`, `acceptance_788_inner_base.rs`,
`acceptance_788_inner_base_holdout.rs`, `test_788_inner_base_bounds.rs`,
`acceptance_789_late_link.rs`, `acceptance_789_late_link_holdout.rs`,
~~~
