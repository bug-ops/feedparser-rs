---
aliases:
  - Encoding Dates and URLs
tags:
  - sdd
  - spec
  - encoding
  - date-parsing
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: Encoding, Dates, Text and URL Resolution

## 1. Overview

Turn raw bytes and strings into UTF-8 text, UTC timestamps, people and absolute URLs.

## 2. User Stories

### US-001: Non-UTF-8 and loose dates

AS A consumer I WANT legacy encodings and date formats understood SO THAT old feeds work.

## 3. Functional Requirements

### FR-001

WHEN parsing bytes THE SYSTEM SHALL first decode a document with a UTF-32LE or UTF-32BE byte
order mark as UTF-32 (checked before the UTF-16 marks; invalid scalar values and a partial trailing
unit become U+FFFD and set `bozo`; FR-002 fallbacks do not apply). A document without a BOM that
starts with `3C 00 00 00` (UTF-32LE) or `00 00 00 3C` (UTF-32BE) is decoded the same way, checked
after the BOM and before the UTF-16 heuristics and any header or declaration label (#590). A document
without a BOM that starts with `<?` in UTF-16LE (`3C 00 3F 00`) or UTF-16BE (`00 3C 00 3F`) is
recognized as UTF-16 (#704). Otherwise it SHALL choose the
encoding by BOM, then the HTTP `Content-Type` charset (only when fetched over HTTP), then the XML
declaration, then UTF-8, using `encoding_rs` labels plus the Python codec names `macroman`,
`mac_roman` and `mac-roman` for Mac Roman (#704). The declaration is honoured only as a
`<?xml ... ?>` at the start of the document (ASCII whitespace may precede it) that closes within the
first 512 bytes. Unknown labels and labels mapping to the `replacement` encoding are skipped, and
the header charset is ignored when the body looks like JSON (first byte after an optional UTF-8 BOM
and ASCII whitespace is `{`). A BOM is never part of the text.

**Priority**: must

### FR-002

WHEN the chosen label is contradicted by the bytes, or decoding with it reports errors, THE
SYSTEM SHALL try, without any replacement characters, UTF-8 and then (for input without a BOM)
the XML declaration encoding, unless that one maps to `replacement` or is itself contradicted.
A label is contradicted when it is single-byte and the body is valid UTF-8 containing non-ASCII
bytes, or it is UTF-16, there is no BOM and the body starts (after ASCII whitespace) with a
single-byte `<`. If a fallback succeeds, `bozo` is true with
`document declared as X was decoded as Y`. Otherwise invalid bytes are replaced with U+FFFD,
using the chosen encoding (UTF-8 if the label was contradicted), and `bozo` is true with
`document is not valid Y; invalid bytes were replaced`.

**Priority**: must

### FR-003

WHEN `parse_date` receives a string THE SYSTEM SHALL try, in order: RFC 3339; RFC 2822 with
relaxed weekday; year only; year-month; ISO 8601 basic (`YYYYMMDD`) and ordinal (`YYYY-DDD`) dates
with a year of 1000 or later; asctime; the format list in `util/date.rs` (ISO, W3C,
RFC 822, US and European forms). The month abbreviation `Sept` is read as `Sep` (#705). ISO 8601
week dates are not parsed. A numeric offset written with a colon after a space
(`12:00:00 +03:00`) is accepted (#699). Values without an offset are treated as UTC. Failure yields no
value, never an error.

**Priority**: must

### FR-004

WHEN an RSS person string is `email (Name)`, `Name <email>`, a bare address or a name THE SYSTEM
SHALL split it into `name` and `email`.

**Priority**: should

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

### FR-006

WHEN a text value exceeds `max_text_length` in XML content THE SYSTEM SHALL truncate it to the
limit at a UTF-8 character boundary and set `bozo` ("Text field exceeds maximum length of N bytes",
N being the limit; ranked after the mismatched-end-tag defect). This covers plain text and xhtml
content and prose markup; a cut markup value drops a trailing unterminated tag or reference. JSON strings are truncated or dropped
without `bozo` as [[json-feed/spec]] FR-012 describes.

**Priority**: must

### FR-007

WHEN a parse result is returned for a recognized or unrecognized format THE SYSTEM SHALL report
in `encoding` the lowercase name of the encoding actually used to decode. A decoding problem sets
`bozo`; its message is stored only if the parser left `bozo_exception` unset.

**Priority**: must

### FR-008

WHEN `extract_charset_from_content_type` reads a header THE SYSTEM SHALL take the first
`;`-separated parameter after the media type whose name equals `charset` ignoring ASCII case,
strip one pair of matching quotes and return the `encoding_rs` canonical name, or nothing if the
parameter is absent, empty or an unknown label. Unquoted values are not cut at whitespace.

**Priority**: must

### FR-009

WHEN an `xml:lang` (or JSON Feed `language`) value is longer than 64 bytes THE SYSTEM SHALL treat
it as absent, without `bozo`.

**Priority**: must

### FR-010

WHEN an xhtml construct is written out THE SYSTEM SHALL write CDATA as escaped text, a self-closed
non-void element as an empty start and end pair, and a void element (the 14 HTML void names) once
as an empty tag with its end tag dropped, so the sanitizer never reads `<div/>` as an opening tag
(#640). Prose values with child elements are written the same way, except that their CDATA stays markup
unless the construct is declared plain text ([[core-parsing/spec]] FR-021, #621).

**Priority**: must

### FR-011

WHEN a text value comes from an element or member that declares no type THE SYSTEM SHALL type it by
its content (#694):

| Source | Type and value |
|--------|----------------|
| RSS 0.9x/1.0/2.0 titles, descriptions, `copyright`, iTunes and Media RSS title and description fallbacks | `text/html` when the value has markup, else `text/plain` |
| A value with child elements in a prose field | `xhtml` ([[core-parsing/spec]] FR-021) |
| Atom text constructs without `type` | `text/plain` (RFC 4287) |
| JSON Feed `title`, `description`, `summary` | `text/plain`, whatever the content |

Whether a value has markup is decided by FR-012. A `text/plain` value is returned decoded and
unescaped: `AT&T` stays `AT&T`, and a no-break space is not turned into `&nbsp;`. Values without a
`*_detail` (RSS and Atom image, textInput and source title or description, `dc_rights`, iTunes and
`media_*` fields) are changed by sanitization only when they have markup or are a lookalike
(FR-012).

`text/plain` values are untrusted and unsanitized: consumers must escape them before rendering as
HTML ([[safety/spec]] FR-016).

**Priority**: must

### FR-012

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
| `<` and a letter, `=` before the `>` (or the end) | it has the shape of a tag with attributes and, when closed, its name holds no `<`, or, when unclosed, it names a safe, active or absorbing element | otherwise |
| `<` and a letter, no `=` | it is closed and named `br`, `hr`, `wbr` (any case) or lowercase `p` | it is closed and its name holds `-` and no `@`; or it names an active element, closed or not; or it is unclosed and names an absorbing element |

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

Active elements: `frameset iframe math noembed noframes noscript plaintext script style svg template
textarea title xmp`. Absorbing elements: `applet audio base button embed form frame input isindex
link meta object portal source track video`. Both lists ignore ASCII case.

So `Vec<T> guide`, `Option<A>`, `if a<b then`, `List<?> api`, `Box<U>`, `Pin<P>` and
`Re: <jane@my-company.com>` are plain text. Any other attribute-less opening tag is plain, as in
Python feedparser, which types a value as HTML only with an end tag or a reference. Deviations from
it: the other rows of the table also mark markup or a lookalike.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

No input panics date, encoding or person-parsing functions. `clippy::string_slice` is denied
workspace-wide.

## 5. Data Model

`jiff::Timestamp`; `BaseUrlContext`; `Person`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Ambiguous `01/02/2024` | First matching format wins: month first |
| UTF-32 BOM | Decoded; `encoding` is `utf-32le` or `utf-32be`; `bozo` only for invalid units: "document is not valid utf-32le; invalid bytes were replaced" (or `utf-32be`) |
| UTF-32 without a BOM, starting with `<` as `3C 00 00 00` or `00 00 00 3C` | Sniffed and decoded as UTF-32, before the UTF-16 heuristics (FR-001) |
| `encoding=` outside a leading XML declaration | Ignored |
| Declared encoding on `parse_str_with_options` input | Ignored ([[core-parsing/spec]] FR-016) |
| HTTP `charset` differs from the XML declaration | The header wins unless contradicted or undecodable (FR-002) |
| UTF-8 bytes declared as a multi-byte legacy encoding (`gbk`, `shift_jis`, ...) | May decode without errors into mojibake with `bozo=false` |
| Wrong single-byte label over bytes of another single-byte encoding | Not detectable: mojibake with `bozo=false` |
| XML text field over `max_text_length` | Kept up to the limit, `bozo` (was: field dropped) |
| CDATA inside an xhtml construct | Written as escaped text and kept (#640) |
| Self-closed non-void element inside xhtml (`<div/>`) | Written as an empty pair `<div></div>`; a void element (14 names) is written once as an empty tag and its end tag dropped (#640) |
| `truncate_to_length` on multi-byte text | Cuts at the last character boundary within the byte limit, so the result never exceeds it |

## 7. Success Criteria

`encoding_integration.rs`, `test_timezone_preservation.rs`, `test_jiff_date_migration.rs`,
`test_url_resolution.rs`, `test_acceptance_535_date_edges.rs`, `test_acceptance_540_no_panic.rs`,
`test_acceptance_541_charset.rs`, `test_acceptance_detection_decoding.rs`,
`test_acceptance_inheritance_bounds.rs`, `test_640_xhtml_cdata_selfclosed.rs`,
`test_text_byte_limit.rs`, `test_694_plain_text_typing.rs`, `test_699_offset_with_colon.rs`,
`test_704_utf16_and_macroman.rs`,
`test_716_plain_text_with_angle_brackets.rs`, `test_739_lookalike_text.rs`,
`test_739_768_holdout.rs`, `test_768_relative_urls.rs`, `test_768_element_base.rs`,
`test_768_source_base.rs`, `test_778_lookalike_origin.rs`, `test_778_holdout.rs`,
`test_779_value_base.rs`, `test_779_holdout.rs`, `acceptance_788_inner_base.rs`,
`acceptance_788_inner_base_holdout.rs`, `test_788_inner_base_bounds.rs`,
`acceptance_789_late_link.rs`, `acceptance_789_late_link_holdout.rs`,
`acceptance_802_inner_base.rs`, `acceptance_803_channel_late_link.rs` and their `_holdout` files, `tests/internal/decode_acceptance.rs` and unit tests pass.

## 8. Agent Boundaries

### Always
- Add date formats only in `util/date.rs`, with tests.

### Ask First
- Reordering date formats (changes meaning of ambiguous input).

### Never
- Parse dates inline in a parser.

## 9. Known Discrepancies and Open Items

- The public `detect_encoding`, `detect_encoding_with_hint`, `convert_to_utf8` and
  `detect_and_convert` do not apply the fallback chain of FR-002; the parser uses its own
  crate-private decoder.
- "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.
- Known residuals of FR-012: lookalikes are typed `text/html` with an escaped value, not `text/plain`
  verbatim, and a lookalike next to real markup is still sanitized.
- Accepted costs of the tag-shape rule (#778, user decision): in a value with no end tag, reference or
  other markup, a tag whose first `=` is spaced or follows a valueless attribute, with an unquoted
  value (`<hr noshade size=1>`, `<img border src=x.png>`, `<font size = 3>`), shows as escaped text;
  and a closed `<...>` with the shape of a tag is stripped whatever its name, so `Map<K, V=u8>` and
  `<int N=3>` still lose the bracketed text.
- A lookalike is now stripped, not escaped, in a declared HTML construct inside RSS (`media:*`,
  `atom:title`, `atom:summary`), in `TextConstruct::html()` values of a hand-built feed, and in RSS
  feeds serialized without the origin and sanitized later.
- In RSS and untyped fields, a truncated tag of an element that sanitizing neither keeps nor has to
  remove, or with an unquoted value after a valueless attribute or a spaced `=`, shows as escaped text.
- Not resolved: podcast URLs, and links inside `CDATA` sections. `<source>` title and rights ignore
  an inner `xml:base`, because their declared type is not kept (#812).
- A relative Atom `id` depends on the base, so for fetched feeds it can change with the request URL.
- The document base of a feed served from another host (a CDN) resolves its relative links to that
  host, and a token in a private feed URL also appears in resolved fragment-only links and in base
  fields. Accepted with #760.
- ISO 8601 week dates (`YYYY-Www-D`) are not parsed; Python feedparser misreads them (assumption, #705).

## See Also

- [[MOC-specs]]
- [[http-fetching/spec]]
