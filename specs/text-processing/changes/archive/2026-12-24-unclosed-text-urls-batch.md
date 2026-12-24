---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: unclosed-text-urls-batch (text-processing)

> [!info]
> Merged into the spec. Change set: #739, #768.

## MODIFIED

### FR-005

Old:

~~~text
| RSS 2.0 | Document base, else the channel `link` | `xml:base` on `rss`, `channel`, `item`, also for byte input | Links, the channel `link` included; a channel `atom:link` stores the resolved `href` (`next_url` too) |
| RSS 1.0 | Document base | `xml:base` | Links, a relative channel `link` included |
| Atom | Document base | `xml:base` | Links |
| JSON Feed | Document base | none | Feed link, `icon`, `logo`, `next_url`, links and author `uri` and avatar; entry link, `external_url`, links, image, enclosures and authors; sets `content[].base` |
~~~

New:

~~~text
| RSS 2.0 | Document base, else the channel `link` | `xml:base` on `rss`, `channel`, `item` and their children, also for byte input | Links, the channel `link` included; a channel `atom:link` stores the resolved `href` (`next_url` too) |
| RSS 1.0 | Document base | `xml:base` on the root, `channel`, `item`, root `image` and their children | Links, a relative channel `link` included |
| Atom | Document base | `xml:base` on the feed, `entry` and their children | Links |
| JSON Feed | Document base | none | Feed link, `icon`, `logo`, `next_url`, links and author `uri` and avatar; entry link, `external_url`, links, image, enclosures and authors; sets `content[].base`; HTML in `content_html` of fetched feeds |

An element's own `xml:base` applies once, and also to URL fields one level further down: person
`uri`, Atom `<source>` `id` and `link`, RSS `image` `url` and `link`, `textInput` `link`.

Also resolved (#768): RSS `docs`, `comments`, `wfw:commentRss`; channel image `url` and `link` and
`textInput` `link`; Atom feed and entry `id` (before it can become the link), `atom:id` in RSS
channels, person `uri`, generator `uri`; Atom `<source>` `links`, `link` and `id`, whose base is
stored in `Source.base` and used for its `title` and `rights`. Kept as written: RSS `guid`
(`entry.link` holds the resolved permalink; Python feedparser resolves the `guid`), RSS `source url`,
`itunes:image`, `media:content`, `media:thumbnail`, licenses, and a reference made only of C0
controls or whitespace.

URLs inside sanitized HTML are resolved by the sanitizer against the value's `base` (the Dublin Core,
iTunes and Media RSS fallbacks record the item or channel base), within the budget of
[[safety/spec]] FR-018. Fragment-only references such as `#fn1` stay as written. The public
`sanitize_feed` does not resolve, and with `sanitize_html` false embedded URLs stay as written.
~~~

### FR-011

Old:

~~~text
`media_*` fields) are changed by sanitization only when they have markup.
~~~

New:

~~~text
`media_*` fields) are changed by sanitization only when they have markup or are a lookalike
(FR-012).
~~~

### FR-012

Old:

~~~text
WHEN a value without a declared type is classified THE SYSTEM SHALL treat it as markup only if it
holds one of the following (`has_markup_signal`, `util/sanitize.rs`; one linear pass, no
allocation). "Closed" means a `>` follows; the tag name ends at whitespace, `/` or `>`.

| Construct | Markup when |
|-----------|-------------|
| `&` | it starts a complete reference (`&name;`, `&#d;`, `&#xh;`) |
| `<!` | always |
| `</` and a letter | always |
| `</` and any other character except `>`, `</` at the end, or `<?` | no `>` follows |
| `<` and a letter | the tag holds `=` before its `>` (or the end); or it is closed and its name holds `-` and no `@`; or its name is an active element, closed or not; or it is closed and named `br`, `hr`, `wbr` (any case) or lowercase `p`; or it is unclosed and names an absorbing element |
~~~

New:

~~~text
WHEN a value without a declared type is classified THE SYSTEM SHALL give it one of three signals
(`markup_signal`, `util/sanitize.rs`; one linear pass, no allocation): markup, lookalike or plain.
"Closed" means a `>` follows; the tag name ends at whitespace, `/` or `>`. One markup construct makes
the whole value markup.

| Construct | Markup when | Lookalike when |
|-----------|-------------|----------------|
| `&` | it starts a complete reference (`&name;`, `&#d;`, `&#xh;`) | never |
| `<!` | always | never |
| `</` and a letter | always | never |
| `</` and any other character except `>`, `</` at the end, or `<?` | never | no `>` follows |
| `<` and a letter, `=` before the `>` (or the end) | it is closed; or it is unclosed, names a safe, active or absorbing element and goes on with attributes to an `=` | otherwise |
| `<` and a letter, no `=` | it is closed and named `br`, `hr`, `wbr` (any case) or lowercase `p` | it is closed and its name holds `-` and no `@`; or it names an active element, closed or not; or it is unclosed and names an absorbing element |

In the cut-tag case, attribute names may follow whitespace or `/`; after a valueless attribute or an
`=` with space before it, the value must be quoted to count (`<img alt src="x` is markup,
`x<b and c = d` is not).

Markup and lookalikes are typed `text/html` (FR-011). Markup is sanitized. A lookalike is escaped
instead of stripped when `sanitize_html` is true (#739), in untyped fields of every format and in
`text/html` details of RSS feeds, where the type was guessed; Atom and JSON Feed details and every
`Content` keep their declared type and are sanitized. With `sanitize_html` false the value is verbatim.
~~~

### Section 9

Old:

~~~text
- Known residuals of FR-012, typed `text/html` and so losing the bracketed text: closed active names
  (`Vec<Title>`), closed hyphenated names (`Map<K-V>`), unclosed active or absorbing names
  (`x<title`, `i<input`), an `=` before the next `>` (`x<y then z=1`), `I </3 it` (#739).
- Not resolved: URLs in embedded HTML, RSS `image` and `comments`, the Atom person `uri`, ids and
  media, iTunes and podcast URLs (#768).
~~~

New:

~~~text
- Known residuals of FR-012 (#778): lookalikes are typed `text/html` with an escaped value, not
  `text/plain` verbatim; a closed `<` with `=` before its `>` (`a<b c=1 > d`) and a lookalike next to
  real markup are still sanitized; in Atom feeds a lookalike in a title or summary taken from Dublin
  Core, iTunes or Media RSS is still stripped.
- In RSS and untyped fields, a truncated tag of an element that sanitizing neither keeps nor has to
  remove, or with an unquoted value after a valueless attribute or a spaced `=`, shows as escaped text.
- Not resolved (#779): URLs in HTML of fields that record no base (`dc_rights`, image and iTunes
  text, `media_*`), and podcast URLs. HTML in Dublin Core, iTunes and Media RSS text elements
  resolves against the item or channel base, not the element's own `xml:base`; `xml:base` is not
  applied to embedded links in `title` or `rights` inside `<source>` or in markup inside XHTML.
- A relative Atom `id` depends on the base, so for fetched feeds it can change with the request URL.
~~~

### Section 7

Old:

~~~text
`test_716_plain_text_with_angle_brackets.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.
~~~

New:

~~~text
`test_716_plain_text_with_angle_brackets.rs`, `test_739_lookalike_text.rs`,
`test_739_768_holdout.rs`, `test_768_relative_urls.rs`, `test_768_element_base.rs`,
`test_768_source_base.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.
~~~

## Deviations

- #739: the value is escaped and typed `text/html` instead of staying verbatim.
- Atom `<source>` URL resolution is included; fragment-only references stay as written (user decisions).
- The parsed base is cached in `BaseUrlContext`; not in the plan, accepted by review.
