---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: open-issue-batch (text-processing)

> [!info]
> Merged into the spec. Change set: #802, #803.

## MODIFIED

### FR-005

Old:

~~~text
### FR-005

WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against the base in
effect, per format:

| Format | Initial base | Declared base | What is resolved |
|--------|--------------|---------------|------------------|
| RSS 2.0 | Document base, else the channel `link` | `xml:base` on `rss`, `channel`, `item` and their children, also for byte input | Links, the channel `link` included; a channel `atom:link` stores the resolved `href` (`next_url` too) |
| RSS 1.0 | Document base | `xml:base` on the root, `channel`, `item`, root `image` and their children | Links, a relative channel `link` included |
| Atom | Document base | `xml:base` on the feed, `entry` and their children | Links |
| JSON Feed | Document base | none | Feed link, `icon`, `logo`, `next_url`, links and author `uri` and avatar; entry link, `external_url`, links, image, enclosures and authors; sets `content[].base`; HTML in `content_html` of fetched feeds |

An element's own `xml:base` applies once, and also to URL fields one level further down: person
`uri`, Atom `<source>` `id` and `link`, RSS `image` `url` and `link`, `textInput` `link`.

Also resolved (#768): RSS `docs`, `comments`, `wfw:commentRss`; channel image `url` and `link` and
`textInput` `link`; Atom feed and entry `id` (before it can become the link), `atom:id` in RSS
channels, person `uri`, generator `uri`; Atom `<source>` `links`, `link` and `id`, whose base is
stored in `Source.base` and used for its `title` and `rights` when they declare no `xml:base` of
their own. Kept as written: RSS `guid`
(`entry.link` holds the resolved permalink; Python feedparser resolves the `guid`), RSS `source url`,
`itunes:image`, `media:content`, `media:thumbnail`, licenses, and a reference made only of C0
controls or whitespace.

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
and `rights` inside `<source>` declared `xhtml`. It is ignored when the `<div>` is not a wrapper.

In a value typed XHTML, an Atom `xhtml` construct or an RSS `description` with child markup
included, an `xml:base` on an element inside it applies to the links of that element and its
descendants (#788): `href`, `src`, and `cite` on `blockquote` and `q`. Nested bases combine, later
siblings use the outer base, a void element's base applies to itself, and an absolute inner base
works without an outer one. A base is adopted by the rule below, so an unsafe or oversized one is
ignored. Attribute values are decoded, resolved and written escaped in double quotes. The budget and
bounds are those of [[safety/spec]] FR-018. Output is verbatim when sanitizing or link resolution is
off.

Fragment-only references such as `#fn1` stay as written. The public `sanitize_feed` does not resolve,
and with `sanitize_html` false embedded URLs stay as written; the recorded field bases are then not
exposed.

WHEN an RSS 2.0 feed without a document base has items before the channel `<link>` THE SYSTEM
SHALL resolve them against that link as if it preceded them, an item's own `xml:base` still winning
(#789). It does so by repeating the kept parse pass once with the link as the base of items only, so
a document takes at most three passes. RSS 1.0 and Atom take no extra pass. Channel fields before
the link stay as written (#803).

The document base exists only for fetched feeds ([[http-fetching/spec]] FR-009). It replaces the
channel `link` as the base, as in Python `feedparser`. A relative `xml:base` that stays relative is
ignored. JSON Feed joins only non-empty relative references, keeps absolute ones as written, and
resolves authors before entries inherit them.

A base is adopted only when its resolved value is a safe http(s) URL of at most 512 bytes: otherwise
the previous base stays in effect, both for resolution and in `TextConstruct.base` and
`Content.base`, and relative URLs stay unresolved when there is none. `BaseUrlContext::update_base`
and `child_with_base` behave the same way, so input without a document base does not report a
relative or unsafe `xml:base` in `*_detail.base`.

WHEN `resolve_relative_uris` is false THE SYSTEM SHALL keep references as written.

**Priority**: must
~~~

New:

~~~text
### FR-005

WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against the base in
effect, per format:

| Format | Initial base | Declared base | What is resolved |
|--------|--------------|---------------|------------------|
| RSS 2.0 | Document base, else the channel `link` | `xml:base` on `rss`, `channel`, `item` and their children, also for byte input | Links, the channel `link` included; a channel `atom:link` stores the resolved `href` (`next_url` too) |
| RSS 1.0 | Document base | `xml:base` on the root, `channel`, `item`, root `image` and their children | Links, a relative channel `link` included |
| Atom | Document base | `xml:base` on the feed, `entry` and their children | Links |
| JSON Feed | Document base | none | Feed link, `icon`, `logo`, `next_url`, links and author `uri` and avatar; entry link, `external_url`, links, image, enclosures and authors; sets `content[].base`; HTML in `content_html` of fetched feeds |

An element's own `xml:base` applies once, and also to URL fields one level further down: person
`uri`, Atom `<source>` `id` and `link`, RSS `image` `url` and `link`, `textInput` `link`.

Also resolved (#768): RSS `docs`, `comments`, `wfw:commentRss`; channel image `url` and `link` and
`textInput` `link`; Atom feed and entry `id` (before it can become the link), `atom:id` in RSS
channels, person `uri`, generator `uri`; Atom `<source>` `links`, `link` and `id`, whose base is
stored in `Source.base` and used for its `title` and `rights` when they declare no `xml:base` of
their own. Kept as written: RSS `guid`
(`entry.link` holds the resolved permalink; Python feedparser resolves the `guid`), RSS `source url`,
`itunes:image`, `media:content`, `media:thumbnail`, licenses, and a reference made only of C0
controls or whitespace.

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
and `rights` inside `<source>` declared `xhtml`. It is ignored when the `<div>` is not a wrapper.

In a value typed XHTML (an Atom `xhtml` construct or an RSS `description` with child markup
included) and in every value whose type the feed does not declare (#802), an `xml:base` on an
element inside it applies to the links of that element and its descendants (#788): `href`, `src`,
and `cite` on `blockquote` and `q`. Undeclared values are RSS titles, descriptions and `copyright`,
escaped ones included; titles, summaries, subtitles and rights taken from Dublin Core, iTunes or
Media RSS; a summary copied from `content:encoded`; and `dc_rights`, iTunes title, subtitle and
summary, `media_title`, `media_description` and image and textInput title and description. So a
`summary` copied from `content:encoded` takes inner bases while `content[0]` does not, and a
`description` can resolve differently from `content:encoded` with the same escaped markup.
Declared Atom `type="html"`, `content:encoded`, the `summary` filled from a `media:description` with
a declared HTML type, JSON Feed and Atom or RSS `<source>` title and rights (#812) keep the base of
the value. Nested bases combine, later siblings use the outer base, a void element's base applies to
itself, and an absolute inner base works without an outer one. A base is adopted by the rule below,
so an unsafe or oversized one is ignored. Attribute values are decoded, resolved and written escaped
in double quotes. The budget and bounds are those of [[safety/spec]] FR-018. Output is verbatim when
sanitizing or link resolution is off.

Accepted limitation: implied end tags are not modelled, so an `xml:base` on an element whose end
tag is omitted stays in effect for its following siblings
(`<li xml:base="http://in.org/">a<li><a href="p">` resolves `p` against `in.org`).

Fragment-only references such as `#fn1` stay as written. The public `sanitize_feed` does not resolve,
and with `sanitize_html` false embedded URLs stay as written; the recorded field bases are then not
exposed.

WHEN an RSS 2.0 feed without a document base has, before the channel `<link>` that becomes its
base, items or a relative URL in `docs`, image `url` or `link`, textInput `link`, `atom:link`
`href`, `atom:id` or `atom:author` `uri` THE SYSTEM SHALL resolve them as if the link preceded them,
an element's own `xml:base` still winning (#789, #803). It does so by repeating the kept parse pass
once with the link as the base of items and of every channel child except the non-empty unprefixed
`<link>`, so a document takes at most three passes. An absolute URL, or `resolve_relative_uris`
false, causes no extra pass. RSS 1.0 and Atom take none.

Limits: the base of a text value before the link (`<title xml:base="sub/">`, relative links in a
description) changes only when one of the items or URLs above causes the pass; and of the `atom`
references only the first relative one is tested, so one that the base leaves unchanged
(`//host/f`) before another relative one can keep both as written.

The document base exists only for fetched feeds ([[http-fetching/spec]] FR-009). It replaces the
channel `link` as the base, as in Python `feedparser`. A relative `xml:base` that stays relative is
ignored. JSON Feed joins only non-empty relative references, keeps absolute ones as written, and
resolves authors before entries inherit them.

A base is adopted only when its resolved value is a safe http(s) URL of at most 512 bytes: otherwise
the previous base stays in effect, both for resolution and in `TextConstruct.base` and
`Content.base`, and relative URLs stay unresolved when there is none. `BaseUrlContext::update_base`
and `child_with_base` behave the same way, so input without a document base does not report a
relative or unsafe `xml:base` in `*_detail.base`.

WHEN `resolve_relative_uris` is false THE SYSTEM SHALL keep references as written.

**Priority**: must
~~~

### Section 9

Old:

~~~text
- Not resolved: podcast URLs; embedded links under an inner `xml:base` in fields without a type, such
  as `itunes:summary`, `dc:rights` and `media:description`, where they resolve against the outer
  base (#802), and inside `CDATA` sections; RSS channel `docs`, image and `textInput` URLs that
  precede the channel `<link>` (#803).
~~~

New:

~~~text
- Not resolved: podcast URLs, and links inside `CDATA` sections. `<source>` title and rights ignore
  an inner `xml:base`, because their declared type is not kept (#812).
~~~

## Deviations

- A summary copied from `content:encoded` takes inner bases, `content[0]` does not.
- `<source>` title and rights keep ignoring inner `xml:base` (#812).
