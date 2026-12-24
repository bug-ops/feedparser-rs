---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: lookalike-text-batch (text-processing)

> [!info]
> Merged into the spec. Change set: #778 to #785.

## MODIFIED

### FR-005

Old:

~~~text
stored in `Source.base` and used for its `title` and `rights`.
~~~

New:

~~~text
stored in `Source.base` and used for its `title` and `rights` when they declare no `xml:base` of
their own.
~~~

### FR-005

Old:

~~~text
URLs inside sanitized HTML are resolved by the sanitizer against the value's `base` (the Dublin Core,
iTunes and Media RSS fallbacks record the item or channel base), within the budget of
[[safety/spec]] FR-018. Fragment-only references such as `#fn1` stay as written. The public
`sanitize_feed` does not resolve, and with `sanitize_html` false embedded URLs stay as written.
~~~

New:

~~~text
URLs inside sanitized HTML are resolved by the sanitizer against the base of each value, within the
budget of [[safety/spec]] FR-018 (#779):

- a value with a `*_detail` or content block uses its `base`; a title or summary taken from Dublin
  Core, iTunes or Media RSS carries the base of the element it was read from;
- a value without one (`dc_rights`, iTunes title, subtitle and summary, `media_title`,
  `media_description`, image and textInput title and description, Atom `<source>` title and rights)
  uses the element-scoped base recorded where it was read, else the feed or entry base, else (source
  text) `Source.base`;
- setting a field again replaces or drops its base, so the last value wins, and an `itunes:image`
  that replaces the RSS image drops the image bases.

The `xml:base` of the single wrapper `<div>` of an XHTML construct applies on top of the construct's
base and becomes the value's base, visible in `*_detail.base` and `content.base`, including `title`
and `rights` inside `<source>` declared `xhtml`. It is ignored when the `<div>` is not a wrapper, and
an `xml:base` on elements below it is not applied (#788).

Fragment-only references such as `#fn1` stay as written. The public `sanitize_feed` does not resolve,
and with `sanitize_html` false embedded URLs stay as written; the recorded field bases are then not
exposed.
~~~

### FR-012

Old:

~~~text
| `<` and a letter, `=` before the `>` (or the end) | it is closed; or it is unclosed, names a safe, active or absorbing element and goes on with attributes to an `=` | otherwise |
~~~

New:

~~~text
| `<` and a letter, `=` before the `>` (or the end) | it has the shape of a tag with attributes and, when closed, its name holds no `<`, or, when unclosed, it names a safe, active or absorbing element | otherwise |
~~~

### FR-012

Old:

~~~text
In the cut-tag case, attribute names may follow whitespace or `/`; after a valueless attribute or an
`=` with space before it, the value must be quoted to count (`<img alt src="x` is markup,
`x<b and c = d` is not).

Markup and lookalikes are typed `text/html` (FR-011). Markup is sanitized. A lookalike is escaped
instead of stripped when `sanitize_html` is true (#739), in untyped fields of every format and in
`text/html` details of RSS feeds, where the type was guessed; Atom and JSON Feed details and every
`Content` keep their declared type and are sanitized. With `sanitize_html` false the value is verbatim.
~~~

New:

~~~text
A tag with attributes, closed or not, goes on after the name with attribute names (after whitespace
or `/`) up to an `=`; after a valueless attribute or an `=` with space before it, the value must be
quoted to count (`<img alt src="x` is markup, `x<b and c = d` is not). The element name does not
matter for a closed one (#778).

Markup and lookalikes are typed `text/html` (FR-011). Markup is sanitized. A lookalike is escaped
instead of stripped when `sanitize_html` is true (#739), in untyped fields of every format and in
`text/html` details whose type the parser guessed. With `sanitize_html` false the value is verbatim.

Each `TextConstruct` records, crate-privately, whether its type was guessed or declared (#778):

| Type | Constructs |
|------|------------|
| Guessed | RSS 0.9x, 1.0 and 2.0 titles, descriptions and other elements without a type; titles, summaries, subtitles and rights taken from Dublin Core, iTunes or Media RSS in every format, Atom included |
| Declared | Atom text constructs, `atom:title` and `atom:summary` with a `type` inside RSS, `media:*` with a declared non-plain `type`, JSON Feed, `TextConstruct::text()` and `html()` |

Declared constructs and every `Content` are sanitized. The origin is serialized (serde and Python
pickle state); data without it loads as declared.
~~~

### section 9

Old:

~~~text
- Known residuals of FR-012 (#778): lookalikes are typed `text/html` with an escaped value, not
  `text/plain` verbatim; a closed `<` with `=` before its `>` (`a<b c=1 > d`) and a lookalike next to
  real markup are still sanitized; in Atom feeds a lookalike in a title or summary taken from Dublin
  Core, iTunes or Media RSS is still stripped.
~~~

New:

~~~text
- Known residuals of FR-012: lookalikes are typed `text/html` with an escaped value, not `text/plain`
  verbatim, and a lookalike next to real markup is still sanitized.
- Accepted costs of the tag-shape rule (#778, user decision): in a value with no end tag, reference or
  other markup, a tag whose first `=` is spaced or follows a valueless attribute, with an unquoted
  value (`<hr noshade size=1>`, `<img border src=x.png>`, `<font size = 3>`), shows as escaped text;
  and a closed `<...>` with the shape of a tag is stripped whatever its name, so `Map<K, V=u8>` and
  `<int N=3>` still lose text (for `<int>` also the text after it, #787).
- A lookalike is now stripped, not escaped, in a declared HTML construct inside RSS (`media:*`,
  `atom:title`, `atom:summary`), in `TextConstruct::html()` values of a hand-built feed, and in RSS
  feeds serialized without the origin and sanitized later.
~~~

### section 9

Old:

~~~text
- Not resolved (#779): URLs in HTML of fields that record no base (`dc_rights`, image and iTunes
  text, `media_*`), and podcast URLs. HTML in Dublin Core, iTunes and Media RSS text elements
  resolves against the item or channel base, not the element's own `xml:base`; `xml:base` is not
  applied to embedded links in `title` or `rights` inside `<source>` or in markup inside XHTML.
~~~

New:

~~~text
- Not resolved: podcast URLs; embedded links under an `xml:base` below the XHTML wrapper `<div>`
  (#788); links of RSS items that precede the channel `<link>` (#789).
~~~
