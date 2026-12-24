---
aliases:
  - XML Namespaces
tags:
  - sdd
  - spec
  - namespaces
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: XML Namespace Extensions

> [!info]
> iTunes and Podcast 2.0 are in [[podcast/spec]].

## 1. Overview

Map common XML extension vocabularies to typed fields.

## 2. User Stories

### US-001: Use extension metadata

AS A consumer I WANT Dublin Core, Media RSS, geo, licence and threading data on the common
types SO THAT I need no second XML pass.

## 3. Functional Requirements

### FR-001

WHEN `xmlns` declarations are read THE SYSTEM SHALL record them in `ParsedFeed::namespaces`
(default namespace under `""`).

**Priority**: must

### FR-002

WHEN a vocabulary below appears THE SYSTEM SHALL populate the listed fields.

| Vocabulary | Elements | Fields | RSS 2.0 | Atom | RSS 1.0 |
|------------|----------|--------|---------|------|---------|
| Dublin Core `dc:` | creator, date, subject, description, publisher, rights, title, language, identifier, contributor | `dc_*`, and fallbacks into common fields | yes | yes | yes |
| Content `content:encoded` | encoded | `Entry::content` | yes | yes | yes |
| Syndication `sy:`/`syn:` | updatePeriod, updateFrequency, updateBase | `FeedMeta::syndication` | yes | yes | yes |
| Media RSS `media:` | content, group, thumbnail, title, description, keywords, category, rating, credit, copyright | `media_*`, tags (FR-014), enclosures | yes | yes | yes |
| GeoRSS `georss:` incl. GML `where` | point, line, polygon, box, where | `r#where` (`GeoLocation`) | yes | yes | yes |
| W3C Geo `geo:` | lat, long | `geo_lat`, `geo_long`, `where` | yes | yes | yes |
| Creative Commons | `creativeCommons:license`, `cc:license` (sets `license` and a `rel="license"` link), bare `license`; `link rel="license"` | `license` | yes | yes | yes |
| Atom in RSS items (channel level: FR-012) | `atom:link`, `id`, `title`, `summary`, `content`, `category`, `author`, `contributor`, `updated`, `published` and the other core text elements | as for Atom entries ([[core-parsing/spec]] FR-029) | yes | native | yes |
| Threading `thr:` | in-reply-to, total, link count/updated | `in_reply_to`, `thr_total`, `Link::thr_*` | yes | yes | yes |
| Slash, WFW | comments, hit_parade, commentRss | `slash_*`, `wfw_comment_rss` | yes | yes | yes |

**Priority**: must

### FR-003

WHEN Dublin Core or Media RSS (and prefixed iTunes) use a non-standard prefix bound to the
canonical URI THE SYSTEM SHALL still recognize them. On item and entry children every
vocabulary of FR-002 is recognized by the URI bound to its prefix (or default namespace) in scope,
where a declaration on the element or an ancestor counts, and by its conventional prefix when no
known URI is bound (FR-009). Channel and feed children are classified the same way (FR-012), and so
are the children of `media:*` and `itunes:category` (FR-013).

**Priority**: should

### FR-004

WHEN GML coordinates are given THE SYSTEM SHALL honour `srsName` axis order for geographic
EPSG codes and `srsDimension`; a coordinate count that does not match the dimension SHALL set
`bozo`. Envelope and MultiSurface forms are supported.

GeoRSS Simple and GML geometries SHALL have at most `max_geo_points` points ([[safety/spec]] FR-006): excess points are dropped silently, and a geometry left below its minimum (line and box 2, polygon 3, point 1) is absent. Validity does not depend on the limit. W3C Geo `geo:lat` and `geo:long` always yield one point and are exempt (#596).

**Priority**: should

### FR-005

WHEN the Dublin Core, Content or Media RSS handlers add to a collection THE SYSTEM SHALL stop at the
`ParserLimits` value (`max_authors`, `max_contributors`, `max_tags` for tags and `dc_subject`,
`max_content_blocks`) and drop extra items without `bozo`. The public handlers take the limits as a
parameter.

**Priority**: must

### FR-006

WHEN a W3C Geo element other than `lat`, `long` or `lon` appears (for example `geo:Point` or
`geo:SpatialThing`) THE SYSTEM SHALL NOT consume it, so that its coordinate children are read,
whatever their order, in RSS 2.0, Atom and RSS 1.0 at feed and entry level.

**Priority**: must

### FR-007

WHEN iTunes or Media RSS elements appear in RSS 2.0 or Atom THE SYSTEM SHALL read them with one
shared implementation (`parser/itunes.rs`: feed and entry iTunes data, owner, categories and the
promotions; `parser/media.rs`: object, meta and text elements, `media:group`, `media:content`
children, feed media). Atom `media:group` children and RSS 1.0 channel `media:*` are parsed. The
two dialects behave alike: an `itunes:category` without `text` is ignored (RSS and Atom); the first
nested subcategory wins; `itunes:image` always wins over the feed image; RSS `media:credit` keeps the
entity `bozo`; an XML error in the `media:content` children sets `bozo`. An Atom feed no longer
copies `itunes:summary` into `subtitle` when it has no subtitle (#632).

**Priority**: must

### FR-008

WHEN an RSS 1.0 channel holds elements of other vocabularies THE SYSTEM SHALL keep native
`title` and `description` ([[core-parsing/spec]] FR-024, #642).

**Priority**: must

### FR-009

WHEN an RSS 2.0 item, RSS 1.0 item or Atom entry has a child that is not a core element of its
format THE SYSTEM SHALL classify it and read it through one shared dispatch, so the three formats
give equal entry fields for equal elements (#714, #697):

- `content:encoded` is the summary fallback, and iTunes elements and `enclosure` are read, in RSS
  1.0 as in RSS 2.0.
- An unprefixed element that is not core (no default namespace, or the format's own) is read as a
  bare iTunes element, then as bare `license`, in all three formats.
- An element bound to an unknown namespace is skipped, unless its prefix is a conventional one of
  FR-002, which is then honoured. In RSS 1.0 an element with an unknown prefix
  is no longer read as `title`, `link` or `description`.

**Priority**: must

### FR-010

WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve RSS 1.0 links, a relative channel
`link` included, against `xml:base` or else the document base ([[text-processing/spec]] FR-005)
(#714, #760).

**Priority**: should

### FR-011

WHEN an RSS 0.90 channel writes its elements with a prefix bound to the RSS 0.90 namespace THE
SYSTEM SHALL read them as core elements (#714).

**Priority**: should

### FR-012

WHEN an RSS 2.0 channel, RSS 1.0 channel or Atom feed has a child that is not a core element of its
format THE SYSTEM SHALL classify it and read it through one shared dispatch
(`parser/feed_ns.rs`), so the three formats give equal feed fields for equal elements (#723):

- Dublin Core, Media RSS, iTunes, Podcast 2.0, GeoRSS, W3C Geo, Syndication and Creative Commons are
  read in all three. RSS 1.0 channels gain iTunes (with the same feed-level promotions as RSS 2.0
  and Atom), Atom and `cc:license`; Atom feeds gain Syndication and `cc:license`.
- From the Atom vocabulary, an RSS channel reads `atom:link` (`rel="next"` sets `next_url`),
  `atom:id` and `atom:author`; other Atom elements there are skipped.
- An unprefixed element that is not core is read as a bare iTunes element, then as bare `license`,
  in all three formats. Python feedparser does neither for Atom or RSS 1.0 feeds (deviation).
- Content, Slash, WFW, Threading and unknown elements are skipped.

**Priority**: must

### FR-013

WHEN an element at any position (feed, channel, item, entry, source, and children of `media:*` and
`itunes:category`) is classified THE SYSTEM SHALL resolve its prefix by the declarations in scope,
inline ones included (#724). If the bound URI is not a known one (unknown, alias, misspelled or
empty), the conventional prefix applies; a URI of another known vocabulary, or of the feed format
itself, wins over the prefix. No element is skipped because a prefix was rebound (#741).

**Priority**: should

### FR-014

WHEN a channel or feed holds `media:keywords` THE SYSTEM SHALL add each non-empty comma-separated
term to `feed.tags`, within `max_tags` and reported once per term, scheme and label (#726).

**Priority**: should

### FR-015

WHEN a `cc:license` or `creativeCommons:license` element gives a URL with an acceptable scheme
([[safety/spec]] FR-009) THE SYSTEM SHALL set `license` from it, at feed and at entry level,
independently of the `rel="license"` link, which a full link collection drops. An unacceptable URL
neither sets nor overwrites `license` (#723). An `rdf:resource` of only whitespace is ignored, so
the element text still gives the URL, and a blank value never replaces a good `license` or
`wfw:commentRss` ([[safety/spec]] FR-009, #801).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

Unknown elements are skipped without setting `bozo`, within the nesting limit.

## 5. Data Model

`SyndicationMeta`, `UpdatePeriod`, `GeoLocation` (`GeoType`, coordinates, `srs_name`),
`InReplyTo`, `MediaContent`, `MediaThumbnail`, `MediaCredit`, `MediaCopyright`, `MediaRating`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Invalid coordinates | No location is produced |
| Conventional prefix rebound to an unknown namespace, at any position | Conventional meaning, element read (FR-013) |
| Dublin Core value where a native value exists | Native `title`, summary, language, id are kept |
| Unresolvable entity inside a geometry | `bozo` |
| Self-closing text element in an RSS 2.0 item | Same as the empty open/close form ([[core-parsing/spec]] FR-017) |
| Unresolvable entity in any namespace element, read or skipped | `bozo` ([[core-parsing/spec]] FR-006) |
| Child elements in Dublin Core `title`, `description`, `rights`, `content:encoded`, Media RSS title or description | Markup kept and sanitized ([[core-parsing/spec]] FR-021); other namespace values end at the first child end tag |
| Empty Dublin Core, `content:encoded`, licence or `wfw:commentRss` element in an RSS item | No overwrite and no empty person, tag or content ([[core-parsing/spec]] FR-019) |
| Empty `dc:language` in an RSS 2.0 or RSS 1.0 channel | Ignored ([[core-parsing/spec]] FR-020) |
| RSS 1.0 channel without `dc:language`, `rdf:RDF xml:lang="fr"` | `feed.language` is `fr` ([[core-parsing/spec]] FR-020, #612) |
| Empty Media RSS `title` or `description`, feed-level iTunes text, Atom `source` children | Do not overwrite or block ([[core-parsing/spec]] FR-019, #639) |
| Line, polygon or envelope over `max_geo_points` | Truncated silently; absent if below the type minimum (FR-004, #596) |

## 7. Success Criteria

`namespace_integration.rs`, `namespace_edge_cases.rs`, `test_georss_cc_namespaces.rs`,
`test_media_namespace.rs`, `test_632_namespace_parity.rs`, `test_642_rss10_channel_qnames.rs`, `test_slash_wfw_namespaces.rs`, `test_thr_namespace.rs` and
`test_threading_namespace.rs`, `test_acceptance_collection_limits.rs` and
`test_namespace_text_bozo.rs`, `test_entity_lang_empty_elements.rs` and
`test_nested_text_and_empty_values.rs`, `test_696_atom_in_rss.rs`,
`test_697_rss10_item_elements.rs`, `test_714_namespace_dispatch.rs`,
`test_723_feed_namespace_dispatch.rs`, `test_724_inline_prefixes_in_nested_elements.rs`,
`test_726_media_keywords_tags.rs`, `test_741_rebound_prefix_positions.rs`, `test_cc_license_url.rs`, `test_namespace_coverage_gaps.rs` and
`test_nested_inline_prefix_end_tags.rs` pass.

## 8. Agent Boundaries

### Always
- Add namespace support in the shared dispatch (`parser/item_ns.rs` for items and entries,
  `parser/feed_ns.rs` for channels and feeds), never in one format parser.
- Use the helpers in `parser/common.rs` for tag matching.

### Ask First
- Adding a vocabulary or changing public field types.

### Never
- Parse dates outside `parse_date`.

## 9. Known Discrepancies and Open Items

- A polygon truncated by `max_geo_points` may be left unclosed.
- A `cc:license` or `creativeCommons:license` with a rejected URL scheme leaves `license` unset but
  still adds a `rel="license"` link with an empty `href` (#817).

## See Also

- [[MOC-specs]]
