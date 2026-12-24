---
aliases:
  - Core Parsing
tags:
  - sdd
  - spec
  - parser
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/plan]]"
---

# Feature: Core Parsing

> [!info] Scope
> Parse entry points, format detection, RSS and Atom element mapping, the bozo pattern.
> JSON Feed: [[json-feed/spec]]. Namespaces: [[namespaces/spec]].

## 1. Overview

A caller passes bytes and receives a `ParsedFeed` (feed metadata, entries, bozo state,
encoding, version, namespaces, HTTP metadata) for RSS, Atom or JSON Feed input.

### Out of Scope

Serializing or generating feeds; autodiscovery of feeds in HTML pages.

## 2. User Stories

### US-001: Parse any common feed

AS A feed consumer I WANT one call that detects the format SO THAT I handle all feeds uniformly.

```
GIVEN a well-formed RSS 2.0 or Atom 1.0 document
WHEN parse() is called
THEN version is "rss20" or "atom10", bozo is false and entries are populated
```

### US-002: Survive broken feeds

AS A feed consumer I WANT partial data and a warning flag SO THAT one broken feed does not stop
processing.

```
GIVEN a truncated XML document with a readable title
WHEN parse() is called
THEN the result is Ok, bozo is true, bozo_exception is set and the title is present
```

## 3. Functional Requirements

### FR-001

WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL check the
input size (FR-014), decode to UTF-8 ([[text-processing/spec]] FR-001, FR-002), detect the format,
run the matching parser, record the lowercase name of the encoding used, set `bozo` on a decoding
problem and, if `sanitize_html` is set, sanitize the result.

**Priority**: must

### FR-002

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL detect JSON Feed as
[[json-feed/spec]] FR-009 describes; otherwise it SHALL classify by the first XML element:

| Root | Condition | Version string |
|------|-----------|----------------|
| `rss` | `version="0.91"`, Netscape DOCTYPE in the first 512 bytes | `rss091n` |
| `rss` | `version="0.91"` otherwise | `rss091u` |
| `rss` | `version="0.92"`, `"0.93"`, `"0.94"` | `rss092`, `rss093`, `rss094` |
| `rss` | version starting with `2.` | `rss20` |
| `rss` | `version="0.90"`, no `version` attribute, any other value including an empty one | `rss` |
| `RDF` | default namespace equals `http://my.netscape.com/rdf/simple/0.9/` (ASCII case-insensitive) | `rss090` |
| `RDF` | otherwise | `rss10` |
| `feed` | the root's own namespace (default, or that of its prefix) is `http://purl.org/atom/ns#` | `atom03` |
| `feed` | anything else | `atom10` |

`rss090` is reported only for a Netscape-namespace `RDF` root, matching Python feedparser (#589).

Every `rss` root SHALL be parsed by the RSS 2.0 parser and every `RDF` root by the RSS 1.0 parser.
The version value alone never sets `bozo`. `detect_format` routes and does not validate.

**Priority**: must

### FR-003

WHEN the format is unknown THE SYSTEM SHALL return `Ok` with `version=""`, `bozo=true`,
`bozo_exception="Feed format not recognized"` and no entries.

**Priority**: must

### FR-004

WHEN XML is malformed or truncated THE SYSTEM SHALL keep the data read so far and set `bozo`.

WHEN reading ends on an XML error that cannot be recovered THE SYSTEM SHALL treat every later read as
end of file, keep the partly read item or entry with what was read (#671), and report
"XML parsing error: ...", which the truncation reason does not replace.

**Priority**: must

### FR-005

WHEN a single channel field, item or entry fails to parse THE SYSTEM SHALL set `bozo`, skip to
its closing tag and continue with siblings.

**Priority**: must

### FR-006

WHEN the RSS 2.0, RSS 1.0 or Atom parser meets an unknown named entity or invalid character
reference in element content, in text it reads as well as in elements it skips or ignores, THE
SYSTEM SHALL set `bozo`; text that is read keeps the reference literally. The entity reason is
"Unresolvable entity in text" everywhere (#609). Only the five XML predefined entities and numeric
references are resolved; DTD-declared entities are never expanded. Attribute values: FR-026.

WHEN several reasons apply in an XML feed THE SYSTEM SHALL keep a reason set by a parser for a
specific field or element (for example "Malformed XML attributes" or a GML dimension mismatch) over
every reason the reader records. The reader reasons rank, highest first: XML parsing error,
mismatched end tag, text truncation, unresolved entity, missing xhtml `div` wrapper, excess nesting
depth, bare `&` in text, bare `&` in an attribute value, then the well-formedness reasons of
FR-027 in the order listed there.

WHEN the RSS 2.0, RSS 1.0 or Atom parser meets a bare `&` in element text (not a reference) THE
SYSTEM SHALL keep it literally (it reads `&amp;` only where the value is typed markup and sanitized,
[[text-processing/spec]] FR-011), keep the item and channel
titles, and set `bozo` through `Defect::BareAmpersand` ("Bare ampersand in text"). An `&` inside
CDATA or a comment is untouched and sets nothing (#662).

**Priority**: must

### FR-007

WHEN parsing RSS 0.9x/2.0 THE SYSTEM SHALL map the channel elements `title`, `link`,
`description` (to `subtitle`), `language`, `pubDate`, `lastBuildDate`, `managingEditor`,
`webMaster`, `generator`, `ttl`, `docs`, `copyright`, `category`, `image`, `cloud`,
`textInput`, `skipHours`, `skipDays`, `atom:link`/`atom10:link` (`rel="next"` sets `next_url`)
and the item elements including `title`, `link`, `guid`, `description`, `pubDate`, `author`,
`category`, `enclosure`, `comments`, `source`.

`skipdays` holds only the weekday names `Monday` to `Sunday`: input is trimmed and matched ignoring
ASCII case, stored in that spelling, once each, in first-seen order; other values are dropped
without `bozo`. A channel `image` without a `url` is ignored without `bozo`, keeps an earlier image
and does not affect the rest of the feed.

**Priority**: must

### FR-008

WHEN an RSS item has a `guid` THE SYSTEM SHALL set `id`; `isPermaLink` defaults to true; a
permalink `guid` supplies `link` when there is no `link` element; `guidislink` is true only for
a permalink `guid` without an explicit `link`. The link taken from a `guid` is provisional: a later
`link` or alternate `atom:link` removes it, so no duplicate alternate link remains (#703).

**Priority**: must

### FR-009

WHEN an RSS item has `pubDate` and no update date (`atom:updated` included) THE SYSTEM SHALL copy it to `updated`; WHEN an
item has content but no summary THE SYSTEM SHALL use the first content block as the summary.

**Priority**: must

### FR-010

WHEN parsing Atom 0.3/1.0 THE SYSTEM SHALL map `title`, `subtitle`/`tagline`, `summary`,
`content`, `id`, `link`, `category`, `author`, `contributor`, `generator`, `icon`, `logo`,
`rights`/`copyright`, `updated`/`modified`, `published`/`issued`, `created`, `source`,
honouring `type` on text constructs (text, html, xhtml; a construct without `type` is `text`,
RFC 4287 3.1.1, #694), `xml:lang` and `xml:base`. Source title and
rights follow their declared `type`.

**Priority**: must

### FR-011

WHEN an Atom feed or entry lacks data THE SYSTEM SHALL apply: feed `id` as `link` if there is
no link; entry `id` as `link` (`guidislink=true`); `published` as `updated`; feed authors (with
`author`) inherited by entries without authors (RFC 4287 4.1.2), within the size limit of
[[safety/spec]] FR-010.

**Priority**: must

### FR-012

WHEN parsing RSS 1.0 or RDF-based RSS 0.90 THE SYSTEM SHALL read `channel`, `item` (`rdf:about`
as `id`), `image` and `textinput` children of the RDF root. A self-closing `<channel/>` consumes no
following element (its `rdf:about` still sets the feed `id`).

**Priority**: must

### FR-013

WHEN the entry count exceeds `max_entries` THE SYSTEM SHALL drop the excess and set `bozo`.
Self-closing entries and items count like any other.

**Priority**: must

### FR-014

WHEN the input of `parse`, `parse_with_limits`, `parse_with_options` or `parse_str_with_options`
exceeds `max_feed_size_bytes` THE SYSTEM SHALL return `Err(FeedError::InvalidFormat)` before
decoding or detection, including for input of unknown format. The format parsers apply the same
check, with the same message, to the decoded text.

**Priority**: must

### FR-015

WHEN an RSS channel `pubDate` or `lastBuildDate` cannot be parsed THE SYSTEM SHALL set `bozo`
and keep the raw string. Unparseable item and Atom dates do not set `bozo`; the parsed value is
absent and the raw `*_str` string is kept.

**Priority**: should

### FR-016

WHEN `parse_str_with_options` receives already decoded text THE SYSTEM SHALL strip one leading
U+FEFF, perform no encoding detection (a declared encoding label is ignored), report
`encoding="utf-8"`, never set `bozo` for decoding and otherwise behave as `parse_with_options`.

**Priority**: must

### FR-017

WHEN an element in an RSS 2.0 item is self-closing and its value is read from element text THE SYSTEM
SHALL treat `<x/>` as `<x></x>` and consume no following sibling. This covers the standard, `source`,
iTunes, Dublin Core, Content, GeoRSS (other than `georss:where`), geo, Slash, WFW, licence and Media
RSS text elements. A self-closing `source` keeps its `url` and has no title.

**Priority**: must

### FR-018

WHEN an Atom `<entry/>` or an RSS 2.0 or RSS 1.0 `<item/>` is self-closing THE SYSTEM SHALL produce
the same entry as for the open and close form, attributes included, subject to FR-013, and consume
no following sibling.

**Priority**: must

### FR-019

WHEN one of the elements below is empty (`<x/>` or `<x></x>`) THE SYSTEM SHALL NOT replace a
non-empty value set earlier, add empty data or block a later value or fallback, as follows.

| Context | Element | Behaviour when empty |
|---------|---------|----------------------|
| RSS 2.0 item | `title`, `description`, `comments`, `pubDate` | The earlier value is kept (`pubDate` also keeps a `dc:date`-derived value); a lone `title` or `description` yields an empty string |
| RSS 2.0 item | `link` | Adds nothing, also when alone, and does not block the permalink `guid` fallback |
| RSS 2.0 item | `guid` | An earlier `id` and its `isPermaLink` state are kept. Alone it gives an empty `id`, `guidislink=false` and no `link` fallback |
| RSS 2.0 item | `author` | The earlier author is kept; a lone element gives `author=""` and no `author_detail`, and does not block `itunes:author` |
| RSS 2.0 item | `category` | No tag is added when both the term and `domain` are empty |
| RSS 2.0 item | `itunes:title`, `author`, `subtitle`, `summary`, `episodeType` | Adds nothing; no empty person |
| RSS 2.0 item | `content:encoded`, `wfw:commentRss`, `creativeCommons:license`, `license` | Adds nothing |
| RSS 2.0 channel | `title`, `description` | The earlier value is kept; a lone element yields an empty string |
| RSS 2.0 channel | `link` | Adds nothing |
| RSS 1.0 item | `title`, `description` | The earlier value is kept; a lone element yields an empty string |
| RSS 1.0 item | `link` | Adds nothing |
| Atom entry | `title`, `id`, `summary` | The earlier value is kept |
| Atom entry | `link` with an empty `href` | Dropped when there is no base URL to stand for it |
| Atom feed | `title`, `subtitle`, `rights`, `generator`, `updated`, `published` | The earlier value is kept; a lone element still yields its empty value |
| Atom feed | `id`, `icon`, `logo` | The earlier value is kept; a lone element sets nothing |
| RSS 1.0 channel | `title`, `description` | The earlier value is kept; a lone element yields an empty string |
| RSS 1.0 channel | `link` | Adds nothing |
| RSS 2.0 channel | `ttl`, `docs`, `creativeCommons:license`, `license` | Adds nothing |
| RSS 2.0 item | `itunes:explicit` | Adds nothing |
| RSS 2.0 item, Atom entry | `itunes:duration`, `explicit`, `episode`, `season`, `episodeType` | Creates no `entry.itunes` when it is the only iTunes value |
| Atom feed and entry | `content:encoded`, Dublin Core elements | Adds nothing |

Dublin Core elements in RSS 2.0 items, and in the open and close form in RSS 1.0 items: `creator`
neither replaces an author or earlier creator nor adds a person (a lone one gives `dc_creator=""`);
`subject` adds no tag, but `dc_subject` records `""`; `rights` does not overwrite (a lone one gives
`rights=""` and `dc_rights=""`); every other empty element, `contributor`, `title` and
`description` included, is ignored.

Dublin Core elements outside RSS 2.0 items (feed and entry level, all dialects) ignore empty text;
their fallbacks fill an empty value and clear its `*_detail`. The public
`dublin_core::handle_feed_element` and `handle_entry_element` do the same.

This deliberately differs from Python feedparser, which for most of these fields lets the empty
element win and loses data. Feed-level iTunes text, Media RSS `title` and `description`, the summary-from-content fallback,
RSS `managingEditor` and `webMaster`, and the children of Atom `source` and `author`, `contributor`,
`updated`, `published` and `summary`/`content` follow the same rule (#639).

Outside RSS 2.0 items a self-closing form of the elements above, `link` with its `href` apart, is
ignored, so only the open and close form yields a lone empty string.

**Priority**: must

### FR-020

WHEN the RSS 2.0 `<rss>` root has a non-empty `xml:lang` THE SYSTEM SHALL use it as the default
language of channel and item text constructs, and as `feed.language` only if neither `<language>`
nor `<dc:language>` sets one.

- `<channel xml:lang>` overrides the root for text constructs, not for `feed.language`; an empty
  value clears the root default.
- An empty `xml:lang` on an RSS 2.0 or RSS 1.0 item clears every inherited language: the
  `<rss>` or `rdf:RDF` default and a language declared on `<channel>`.
- An empty `<language>` or `<dc:language>` in an RSS 2.0 channel is ignored: it sets no empty
  string and overwrites no value.
- An RSS 1.0 channel without `dc:language` takes `feed.language` from a non-empty `xml:lang` on the
  `rdf:RDF` root; `dc:language` wins. Python feedparser 6.0.14 does not do this, a deliberate
  deviation consistent with the RSS 2.0 rule (#612).

**Priority**: must

### FR-021

WHEN an element read as text by an XML parser contains child elements THE SYSTEM SHALL consume the
whole element, so no child is taken for a field of the enclosing feed or entry, and SHALL build the
value by field kind:

- Sanitized prose fields (the fields of [[safety/spec]] FR-001: titles, subtitles, descriptions,
  summaries, rights, content, `content:encoded`, iTunes and Media RSS text, Dublin Core `title`,
  `description` and `rights`, image, textInput and source text) keep the child markup (#621). The value
  is the inner XML of the element and, where the field has a type, is typed `xhtml` (content: `application/xhtml+xml`) whatever type the
  feed declared.
- Other prose fields (podcast funding message, soundbite title) keep the text of the element and of
  every descendant, in document order, and drop the markup.
- Every other field (ids, URLs, dates, person names and the like) keeps the value up to the first child
  end tag, so `<author><name>A</name><uri>u</uri></author>` is `A`.

In a markup value, references in the text before the first child stay as written, and CDATA stays
markup, except in an Atom construct of type `text` (declared or by default) or `text/plain`
content, where it is literal text.
A value without child elements is the decoded text. The value never exceeds `max_text_length` bytes
before sanitization and a cut leaves no partial tag or reference; a cut sets `bozo`.

Content inside child elements nested beyond `max_nesting_depth` is dropped and sets `bozo` ("XML nesting
depth exceeds maximum"); direct text, the element, its siblings and later items are kept. The event loop
that opens a child element is the only place that decrements the nesting depth again, so an over-limit
item leaves the depth unchanged for its siblings (#608). W3C Geo wrappers are not consumed
([[namespaces/spec]] FR-006).

**Priority**: must

### FR-022

WHEN an Atom text construct or content has `type="xhtml"` THE SYSTEM SHALL strip a wrapper that is
the only element and whose local name is `div` (`<div/>` gives an empty value), keep its inner
markup, and ignore whitespace, comments, whitespace character references and whitespace-only CDATA
around it without `bozo`. WHEN anything else surrounds the wrapper, or the first or only element is
not a `div`, or there is more than one element, THE SYSTEM SHALL keep the whole construct, wrapper
markup included, and set `bozo` ("xhtml text construct without a div wrapper"), so no part of it is
read as an entry field. WHEN there is no element at all THE SYSTEM SHALL yield an empty value and
set the same `bozo`. An XML error inside the construct sets `bozo` ("XML parsing error: ...") and
keeps the content read so far, also when the document ends inside the wrapper. Constructs that the
parser skips are not checked (#620). While reading, the construct applies `max_nesting_depth` and
`max_text_length`: an element at the depth limit is dropped with its content, text past the budget
is cut at a character boundary and later content is discarded, and either sets `bozo`, so an
oversized construct cannot grow the buffer beyond the limit (#643).

**Priority**: must

### FR-023

WHEN an XML end tag is mismatched or unmatched THE SYSTEM SHALL resynchronise, keep the enclosing
item and later items, and set `bozo` ([[safety/spec]] FR-013, #641). WHEN an XML text field exceeds
`max_text_length` THE SYSTEM SHALL truncate it and set `bozo` ([[text-processing/spec]] FR-006).
WHEN an RSS 1.0 element or entry skip exceeds `max_nesting_depth` (or hits ill-formed XML while
skipping) THE SYSTEM SHALL set `bozo` (the first message wins), drain to the closing tag of the
skipped element and continue, as RSS 2.0 and Atom do, instead of returning `Err` (#654).

WHEN the XML reader returns a `SyntaxError` THE SYSTEM SHALL recreate the reader from the next `<`
and continue, at most once per `SyntaxError` kind; a second error of the same kind (for example a
second broken CDATA) ends reading (FR-004) (#663).

WHEN the first pass resynchronised, or the input ended with an item still open below another item
(a damaged feed that is also truncated, #685), THE SYSTEM SHALL run a second pass that implies end tags before the
format's item or entry start tag (`item` for RSS 2.0 and RSS 1.0, `entry` for Atom) and SHALL take its
result only when it has strictly more entries (#668, #669, #670). The first pass records which
elements it closed because they were left open, elements nested beyond `max_nesting_depth` included
([[safety/spec]] FR-013, #686). The record holds at most `max_entries * 8` elements, clamped to
4096..=1048576 (80 000 at the defaults), and is bounded by that count, not by the depth limit, so
recovery follows the entry limit (#763). Items count as records: with 10 000 entries, 8 other
elements left open in every item give 8888 entries. An implied end of an element nested beyond the
depth limit carries its recorded name, so name-matched skipping counts it (#762). In the second pass:

- An item that is open innermost, with no other item open above the container, is closed as the
  direct predecessor of the new item.
- An open item with elements above it is closed only when the first pass recorded the item and every
  element above it as left open; so an item inside a properly closed foreign or xhtml subtree closes
  nothing. Elements nested beyond the depth limit are included: all of them must be known to be left
  open, and past the record cap nothing is closed (#762).
- The RSS 1.0 `channel` is closed implicitly only when the first pass recorded it as left open, so the
  items of an unclosed `channel` are extracted.

An RSS 1.0 item is `item`, unprefixed or with a prefix that no declaration in scope (the start tag
itself, its open ancestors, then the root) binds to a namespace other than RSS 1.0 or RSS 0.90
(`http`/`https`, trailing slash and case ignored). Recovery in every format resolves prefixes the
same way, so a locally declared foreign `item` creates no entry (#687).

WHEN an end tag of the item container (`channel`, `rdf:RDF`, `feed`) or of one of its ancestors is
followed by further item start tags THE SYSTEM SHALL hold it back and read those items. An end tag
that is out of place sets `bozo`; a well-formed RSS 1.0 `</channel>` before its items does not. A
following container start tag applies the held end first; a self-closing container does not (#702).

WHEN a `<textInput>` is nested inside a `<textInput>` THE SYSTEM SHALL count the nesting so the
inner end tag does not end the outer element.

**Priority**: must

### FR-024

WHEN parsing an RSS 1.0 channel THE SYSTEM SHALL match the standard elements (`title`, `link`,
`description`, ...) by qualified name: unprefixed, or with a prefix bound to the RSS 1.0 namespace,
so a `dc:title` or `media:*` element never replaces a native value (#642).

**Priority**: must

### FR-025

WHEN the public API changes THE SYSTEM SHALL keep it compatible by construction: every public
output type, `ParserLimits`, `ParseOptions`, `FeedHttpResponse`, `LimitError`, `FeedError`,
`FeedVersion`, `GeoType`, `GeoLocation`, `SyndicationMeta` and the media and podcast types are
`#[non_exhaustive]` (54 types; `clippy::exhaustive_structs` and `clippy::exhaustive_enums` warn on
new ones; `TextType` and `UpdatePeriod` stay closed with `#[expect]`). Types with required
fields have `new(..)` constructors and no `Default`: `Generator::new(name)`,
`ItunesCategory::new(text)`, `PodcastPerson::new(name)`, `FeedHttpResponse::new(status, url)` and
`new(url)` for `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`, `PodcastFunding` and
`PodcastTranscript`. `Source` derives `Default`.
`FeedError::XmlError` holds the opaque `XmlParseError` (exported at the crate root; `source()`
returns the `quick_xml` error). The parser never returns this variant (XML errors are reported through
`bozo`); `FeedError::xml` exists only for tests. `FeedError` has no
JSON or URL variants (nothing produced them); the opaque `UrlParseError` exists only with the
`http` feature, for `FetchError::InvalidUrl`. CI runs `cargo semver-checks` on pull requests
([[constitution]] section V; #637).

**Priority**: must

### FR-026

WHEN an XML parser reads an attribute value THE SYSTEM SHALL decode the predefined entities and numeric
references, including Atom `link`, `category`, `generator` `uri` and `version`, `content` `src` and
enclosure and media attributes (#680, #682), so URL checks see the decoded value.

WHEN an attribute value holds a bare `&` or an unknown entity THE SYSTEM SHALL keep that text
literally, decode the rest, keep the element and set `bozo` ("Bare ampersand in attribute value" or
"Unresolvable entity in text"), also for elements it skips (#673).

**Priority**: must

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

A candidate is a root only when no element opened before it is closed after it (#719). An element
that is never closed therefore opens no level and cannot hide the root, while a feed quoted inside
properly closed markup stays unrecognized. Names are matched per element, ignoring ASCII case;
comments, CDATA, `script` and `style` content, void and self-closed tags open nothing. The search
is linear in the input and tracks at most 65536 distinct element names; further names open no level.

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

WHEN an RSS 2.0 or RSS 1.0 channel holds `atom:id` or `atom:author` THE SYSTEM SHALL set `feed.id` from the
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

### FR-032

WHEN an RSS 2.0 item, an Atom feed, entry or `source` child is compared with the core elements of
its format THE SYSTEM SHALL accept an unprefixed name, or the local name of a prefix bound in scope to the format's
own namespace (#717). Namespace URIs are compared as feeds misspell them: `http` or `https`, with or
without the trailing slash, ignoring ASCII case. The Atom namespaces are
`http://www.w3.org/2005/Atom` and `http://purl.org/atom/ns#`, so prefixed Atom feeds are read and a
misspelled URI keeps titles and entries.

An Atom entry boundary follows the reader's implied-end rule instead (FR-023): an `entry` with an
unbound prefix is still an entry, while an unbound core child such as `<x:title>` is skipped. Both
documents set `bozo` ("Undeclared namespace prefix").

**Priority**: must

### FR-033

WHEN an `item` is a direct child of the `<rss>` root THE SYSTEM SHALL read it as a channel item
(#718). A missing `channel` alone sets no `bozo`. In the recovery pass of FR-023 the `rss` element
holds the items when no `channel` is open, so items that follow an unclosed `<item>` in a
channel-less document are extracted.

**Priority**: must

### FR-034

WHEN the `parse_file` or `parse_url` example gets a first argument THE SYSTEM SHALL parse only that
file or URL and exit non-zero on failure (#780). Without one the demo runs. The `parse_file`,
`error_handling` and `podcast_feed` examples resolve their fixtures from `CARGO_MANIFEST_DIR`, so
they run from any directory (#790), and `parse_url` prints `bozo` and its reason when set (#791).

**Priority**: should

### FR-035

WHEN `test_780_examples` or `acceptance_790_examples` runs an example binary that is missing, or
older than a source listed in its dep-info (or such a source is gone, or the dep-info is empty), THE
SYSTEM SHALL fail with the command that builds it instead of running it (#793).

**Priority**: should

## 4. Non-Functional Requirements

### NFR-REL-001

No feed input may cause a panic. `clippy::string_slice` and `clippy::unreachable` are denied
workspace-wide.

### NFR-MNT-001

Parser functions stay under 100 lines. `parse_itunes_category` (`parser/itunes.rs`) is a 16-line dispatcher over `push_category` and `parse_orphan_subcategories` (#592, #656).

### NFR-PERF-001

[NEEDS CLARIFICATION: no throughput or memory target is defined; criterion benches exist in
`crates/feedparser-rs-core/benches/`.]

### NFR-PERF-002

The RSS, Atom, RSS 1.0 and JSON Feed parsers reserve `min(max_entries, data_len / 1024)` entries
before parsing, with no fixed floor, so a small feed reserves nothing (#591).
Known limitation: the JSON Feed peak for 9000 entries meets its target (60.0 MB to 38.8 MB), but
RSS peaks at 61.3 MB (40.6 MB before #574) and Atom at 49.1 MB; a smaller divisor breaks the
heap-proportionality tests.

### NFR-PERF-003

The per-text-event well-formedness checks (disallowed XML characters and `]]>`) SHALL be written so
that they vectorize, with the same results as a character-by-character scan (#747).

## 5. Data Model

| Entity | Description | Key attributes |
|--------|-------------|----------------|
| `ParsedFeed` | Parse result | `feed`, `entries`, `bozo`, `bozo_exception`, `encoding`, `version`, `namespaces`, `status`, `href`, `etag`, `modified`, `headers` (feature `http`) |
| `FeedMeta` | Feed-level metadata | titles with `*_detail`, links, people, dates with `*_str`, tags, image/icon/logo, RSS channel extras, namespace data |
| `Entry` | One item | `id`, texts, `content`, links, enclosures, `image`, dates with `*_str`, people, tags, `source`, namespace data |
| `FeedVersion` | Closed enum of dialects, including `Rss093`, `Rss094` and `RssUnknown` (`rss`) | see FR-002 and [[json-feed/spec]] FR-009 |
| `Url` | String newtype holding a URL with an acceptable scheme, a relative reference or `""` | [[safety/spec]] FR-009; only the scheme is checked, not SSRF protection |
| `MimeType`, `Email` | String newtypes without validation | |

Dates are `jiff::Timestamp` (UTC).

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Empty input or HTML page | FR-003 |
| Well-formed `<rss>` without a `<channel>`, empty included | Root items read, no `bozo` (FR-033) |
| Truncated `<rss>` without a `<channel>` | `bozo`, "Root element is not closed" (FR-027) |
| Bytes invalid in, or contradicting, the declared encoding | Data extracted where possible, `bozo` set ([[text-processing/spec]] FR-002) |
| Nesting beyond `max_nesting_depth` | Inline markup and categories are dropped ("XML nesting depth exceeds maximum"); a skipped unknown element abandons its item ("... exceeds maximum of N"); `bozo` |
| Attribute errors in an RSS element | Remaining attributes used, `bozo` set |
| Namespace declarations over `max_namespaces` | Extra ones dropped, `bozo` set |
| `compat::is_valid_version` | True exactly for the strings of FR-002, `json10` and `json11`; `rss091` and the empty string are rejected |
| Self-closing RSS `<item/>` or Atom `<entry/>` | An entry is produced (FR-018) |
| Empty element after one with a value | The value is kept in the cases of FR-019 |
| Child elements inside a prose field | Markup kept and typed `xhtml` in sanitized fields, text only elsewhere (FR-021) |
| Child elements inside an id, URL, date or name field | Value ends at the first child end tag (FR-021) |
| xhtml construct without a `div` wrapper, or with content around it | Content kept, `bozo` (FR-022) |
| Whitespace, comments or whitespace CDATA around the `div` wrapper | Stripped, no `bozo` (FR-022) |
| Mismatched or stray end tag | Resynchronised, `bozo` (FR-023) |
| Second `SyntaxError` of the same kind | Reading ends, the partial item is kept, `bozo` (FR-004, FR-023) |
| Document truncated inside the last item | The partial item is kept, `bozo` (FR-004) |
| Elements left open inside an item | Later items are extracted, `bozo` (FR-023) |
| Bare `&` in an attribute value | Element kept, `bozo` (FR-026) |
| Bare `&` in RSS 2.0, RSS 1.0 or Atom text | Kept literally, titles kept, `bozo` (FR-006) |
| XML text over `max_text_length` | Truncated, `bozo` (FR-023) |
| Nesting overflow while skipping an RSS 1.0 element or entry | Resynchronised, `bozo`, no `Err` (FR-023) |
| `bozo` raised several times | Not uniformly first-wins; some later messages replace earlier ones |

## 7. Success Criteria

| ID | Metric | Target |
|----|--------|--------|
| SC-001 | Workspace tests and doctests | pass |
| SC-002 | Well-formed fixtures in `tests/fixtures/` | `bozo=false` |
| SC-003 | `test_acceptance_detection_decoding.rs`, `test_self_closing_elements.rs`, `test_channel_image_and_keywords.rs`, `test_acceptance_inheritance_bounds.rs`, `test_entity_lang_empty_elements.rs`, `test_nested_text_and_empty_values.rs`, `test_empty_elements_and_xhtml_wrapper.rs`, `test_639_empty_elements.rs`, `test_641_mismatched_end_tags.rs`, `test_642_rss10_channel_qnames.rs`, `test_662_bare_ampersand.rs`, `test_663_resync_recovery.rs`, `test_609_entity_reason.rs`, `test_621_prose_markup.rs`, `test_668_unclosed_in_item.rs`, `test_669_broken_markup_split.rs`, `test_670_rss10_item_names.rs`, `test_671_partial_item.rs`, `test_673_bare_ampersand_attribute.rs`, `test_680_atom_attribute_unescape.rs`, `test_682_atom_attributes.rs`, `test_recovery_edges.rs`, `test_recovery_review.rs`, `test_685_truncated_recovery.rs`, `test_687_local_item_prefix.rs`, `test_696_atom_in_rss.rs`, `test_698_rss_authors.rs`, `test_700_damaged_prolog.rs`, `test_700_701_scan_linear.rs`, `test_701_well_formedness.rs`, `test_702_items_after_container.rs`, `test_702_stray_container_end.rs`, `test_703_guid_link.rs`, `test_717_prefixed_atom.rs`, `test_718_rss_root_items.rs`, `test_719_resync_past_unclosed_elements.rs`, `test_channelless_rss_and_misspelled_atom.rs`, `test_686_recovery_past_depth_limit.rs`, `test_780_examples.rs`, `test_785_shared_image.rs`, `test_785_holdout.rs`, `acceptance_790_examples.rs` | pass |

## 8. Agent Boundaries

### Always
- Add happy-path, bozo and limit tests for parser changes.

### Ask First
- Changing public types or version strings.

### Never
- Return `Err` or panic for merely malformed content.

## 9. Known Discrepancies and Open Items

- Empty elements outside the FR-019 list may still overwrite values or block fallbacks.
- Past the record cap of FR-023 recovery stops, and a closed item beyond the depth limit can again
  cost earlier ones; `bozo` is set. This is a deliberate memory bound.
- A repeated single-valued URL field with a rejected scheme (RSS `docs`, `comments`,
  `wfw:commentRss`, image and `textInput` URLs; Atom `icon`, `logo`, generator `uri`) replaces an
  earlier good value with `""` (#801).
- RSS channel URL fields before the channel `<link>` stay relative (#803).
- Some conditions of Atom feed and entry link selection are not pinned by a test (#805).

## See Also

- [[MOC-specs]]
- [[safety/spec]]
