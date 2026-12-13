---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: plain-text-parity (core-parsing)

> [!info]
> Merged into the spec. Change set: #685, #687, #696, #698, #700, #701, #702, #703, #706, #707.

## ADDED

### FR-027

WHEN an XML document is not well-formed THE SYSTEM SHALL keep the extracted data and set `bozo`
(#701), also in these cases, with the reason given (ranked in this order, below the FR-006 reasons):

| Case | `bozo_exception` |
|------|------------------|
| `<` inside a tag or attribute value | `'<' inside a tag or attribute value` |
| A second root or non-blank content after the root | `Content after the root element` |
| Non-blank text before the root | `Text before the root element` |
| Element or attribute prefix declared nowhere in scope | `Undeclared namespace prefix` |
| Character that XML 1.0 does not allow | `Character not allowed in XML` |
| `]]>` in text | `']]>' in text` |
| Input ends with the root element open | `Root element is not closed` |

Whitespace, comments and processing instructions around the root, and prefixes declared on any
ancestor, set nothing.

**Priority**: must

### FR-028

WHEN no feed root can be read at the start of an XML document (damaged XML declaration or DOCTYPE,
markup printed before the root) THE SYSTEM SHALL resynchronise to the first feed root element
(`rss`, `feed`, `RDF`, `rdf:RDF`), parse from there and set `bozo` ("Damaged XML prolog before the
root element" unless the parser recorded a reason). `detect_format` reports the same format (#700).

**Priority**: must

### FR-029

WHEN an RSS 2.0 or RSS 1.0 item holds a core element and an element of another vocabulary that map
to one field THE SYSTEM SHALL let the last non-empty value in document order win: `title` and
`atom:title` (the flat value and `title_detail` change together), `link` and alternate `atom:link`
(a new alternate link is added unless one with the same `href` exists), `guid` and `atom:id`,
`pubDate` and `atom:published`, `description` and `atom:summary`. `atom:content` and
`content:encoded` are appended to `content` in document order. Other `atom:link` relations are
appended to `links`; `atom:link rel="enclosure"` and `enclosure` with one URL give one enclosure
(#696, #703).

WHEN an RSS 2.0 channel holds `atom:id` or `atom:author` THE SYSTEM SHALL set `feed.id` from the
last non-empty `atom:id`, append `atom:author` to `feed.authors` and set `feed.author` from it only
when unset.

**Priority**: must

### FR-030

WHEN an RSS item holds `author`, `itunes:author`, `dc:creator` or `atom:author` THE SYSTEM SHALL
append every non-empty one to `authors` (up to `max_authors`) in document order and let the last set
`author` and `author_detail`; for the RSS `author` element the flat `author` keeps the raw string
(#698). Atom entries keep the first author.

WHEN `category`, `atom:category`, `dc:subject` or `itunes:keywords` add tags THE SYSTEM SHALL report
a tag with one term, scheme and label once (#706, [[podcast/spec]] FR-014).

**Priority**: must

### FR-031

WHEN the core feature `serde` is enabled (off by default) THE SYSTEM SHALL implement `Serialize`
and `Deserialize` for the result types. Deserialization bypasses `ParserLimits` and sanitization,
so it is for round trips of data the crate produced (#707).

**Priority**: should

## MODIFIED

### FR-006 bare ampersand

Old:

~~~text
SYSTEM SHALL keep it literally (it reads `&amp;` after sanitization), keep the item and channel
titles,
~~~

New:

~~~text
SYSTEM SHALL keep it literally (it reads `&amp;` only where the value is typed markup and sanitized,
[[text-processing/spec]] FR-011), keep the item and channel
titles,
~~~

### FR-006 reason ranking

Old:

~~~text
depth, bare `&` in text, bare `&` in an attribute value.
~~~

New:

~~~text
depth, bare `&` in text, bare `&` in an attribute value, then the well-formedness reasons of
FR-027 in the order listed there.
~~~

### FR-008 guid and link

Old:

~~~text
permalink `guid` supplies `link` when there is no `link` element; `guidislink` is true only for
a permalink `guid` without an explicit `link`.
~~~

New:

~~~text
permalink `guid` supplies `link` when there is no `link` element; `guidislink` is true only for
a permalink `guid` without an explicit `link`. The link taken from a `guid` is provisional: a later
`link` or alternate `atom:link` removes it, so no duplicate alternate link remains (#703).
~~~

### FR-009 updated copy

Old:

~~~text
WHEN an RSS item has `pubDate` and no update date THE SYSTEM SHALL copy it to `updated`;
~~~

New:

~~~text
WHEN an RSS item has `pubDate` and no update date (`atom:updated` included) THE SYSTEM SHALL copy it to `updated`;
~~~

### FR-010 untyped constructs

Old:

~~~text
honouring `type` on text constructs (text, html, xhtml), `xml:lang` and `xml:base`.
~~~

New:

~~~text
honouring `type` on text constructs (text, html, xhtml; a construct without `type` is `text`,
RFC 4287 3.1.1, #694), `xml:lang` and `xml:base`.
~~~

### FR-021 CDATA literal text

Old:

~~~text
markup, except in an Atom `type="text"` construct or `text/plain` content, where it is literal text.
~~~

New:

~~~text
markup, except in an Atom construct of type `text` (declared or by default) or `text/plain`
content, where it is literal text.
~~~

### FR-023 second pass trigger

Old:

~~~text
WHEN the first pass resynchronised THE SYSTEM SHALL
~~~

New:

~~~text
WHEN the first pass resynchronised, or the input ended with an item still open below another item
(a damaged feed that is also truncated, #685), THE SYSTEM SHALL
~~~

### FR-023 item names

Old:

~~~text
An RSS 1.0 item is `item`, unprefixed or with a prefix that the root does not bind to a namespace
other than RSS 1.0 or RSS 0.90 (`http`/`https`, trailing slash and case ignored).
~~~

New:

~~~text
An RSS 1.0 item is `item`, unprefixed or with a prefix that no declaration in scope (the start tag
itself, its open ancestors, then the root) binds to a namespace other than RSS 1.0 or RSS 0.90
(`http`/`https`, trailing slash and case ignored). Recovery in every format resolves prefixes the
same way, so a locally declared foreign `item` creates no entry (#687).

WHEN an end tag of the item container (`channel`, `rdf:RDF`, `feed`) or of one of its ancestors is
followed by further item start tags THE SYSTEM SHALL hold it back and read those items. An end tag
that is out of place sets `bozo`; a well-formed RSS 1.0 `</channel>` before its items does not. A
following container start tag applies the held end first; a self-closing container does not (#702).
~~~

### Edge case bare ampersand

Old:

~~~text
| Bare `&` in RSS 2.0, RSS 1.0 or Atom text | Kept as `&amp;`, titles kept, `bozo` (FR-006) |
~~~

New:

~~~text
| Bare `&` in RSS 2.0, RSS 1.0 or Atom text | Kept literally, titles kept, `bozo` (FR-006) |
~~~

### Success criteria

Old:

~~~text
`test_680_atom_attribute_unescape.rs`, `test_682_atom_attributes.rs`, `test_recovery_edges.rs`, `test_recovery_review.rs` | pass |
~~~

New:

~~~text
`test_680_atom_attribute_unescape.rs`, `test_682_atom_attributes.rs`, `test_recovery_edges.rs`, `test_recovery_review.rs`, `test_685_truncated_recovery.rs`, `test_687_local_item_prefix.rs`, `test_696_atom_in_rss.rs`, `test_698_rss_authors.rs`, `test_700_damaged_prolog.rs`, `test_700_701_scan_linear.rs`, `test_701_well_formedness.rs`, `test_702_items_after_container.rs`, `test_702_stray_container_end.rs`, `test_703_guid_link.rs` | pass |
~~~

### Open items

Old:

~~~text
- Items of a feed that is both damaged and truncated are not recovered (#685).
- Recovery stops at about half of `max_nesting_depth` items when every item leaves an element open (#686).
- A foreign `item` whose prefix is declared on the element itself is still taken for an item (#687).
~~~

New:

~~~text
- Recovery stops at about half of `max_nesting_depth` items when every item leaves an element open (#686).
- A prefixed Atom feed (`<a:feed xmlns:a=...>`) yields no entries with `bozo=false` (#717).
- RSS items outside a `channel` are dropped and the document is reported as truncated (#718).
- The feed root is not found when an unclosed element precedes it (#719).
- Feed-level namespace dispatch is written separately per format (#723).
~~~

## REMOVED

(none)
