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
| Syndication `sy:`/`syn:` | updatePeriod, updateFrequency, updateBase | `FeedMeta::syndication` | yes | no | yes |
| Media RSS `media:` | content, group, thumbnail, title, description, keywords, category, rating, credit, copyright | `media_*`, tags, enclosures | yes | yes | channel only |
| GeoRSS `georss:` incl. GML `where` | point, line, polygon, box, where | `r#where` (`GeoLocation`) | yes | yes | yes |
| W3C Geo `geo:` | lat, long | `geo_lat`, `geo_long`, `where` | yes | yes | yes |
| Creative Commons | `creativeCommons:license`, `license` elements (RSS 2.0); `link rel="license"` (Atom) | `license` | yes | yes | no |
| Threading `thr:` | in-reply-to, total, link count/updated | `in_reply_to`, `thr_total`, `Link::thr_*` | yes | yes | yes |
| Slash, WFW | comments, hit_parade, commentRss | `slash_*`, `wfw_comment_rss` | yes | yes | no |

**Priority**: must

### FR-003

WHEN Dublin Core or Media RSS (and prefixed iTunes) use a non-standard prefix bound to the
canonical URI THE SYSTEM SHALL still recognize them. The other vocabularies are matched by
literal prefix, except the Podcast namespace ([[podcast/spec]] FR-010). The public handlers in
`namespace/cc.rs` are not called by any parser.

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
`test_nested_text_and_empty_values.rs` pass.

## 8. Agent Boundaries

### Always
- Use the helpers in `parser/common.rs` for tag matching.

### Ask First
- Adding a vocabulary or changing public field types.

### Never
- Parse dates outside `parse_date`.

## 9. Known Discrepancies and Open Items

- A polygon truncated by `max_geo_points` may be left unclosed.

## See Also

- [[MOC-specs]]
