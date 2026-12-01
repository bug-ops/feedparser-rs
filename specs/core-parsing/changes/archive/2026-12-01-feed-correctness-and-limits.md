---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: feed-correctness-and-limits (core-parsing)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-016, FR-017**

> ### FR-016
>
> WHEN `parse_str_with_options` receives already decoded text THE SYSTEM SHALL strip one leading
> U+FEFF, perform no encoding detection (a declared encoding label is ignored), report
> `encoding="utf-8"`, never set `bozo` for decoding and otherwise behave as `parse_with_options`.
>
> **Priority**: must
>
> ### FR-017
>
> WHEN an element in an RSS 2.0 item is self-closing and its value is read from element text THE SYSTEM
> SHALL treat `<x/>` as `<x></x>` and consume no following sibling. This covers the standard, `source`,
> iTunes, Dublin Core, Content, GeoRSS (other than `georss:where`), geo, Slash, WFW, licence and Media
> RSS text elements. A self-closing `source` keeps its `url` and has no title.
>
> **Priority**: must

**NFR-PERF-002**

> ### NFR-PERF-002
>
> Parsing does not reserve capacity for `max_entries` entries in advance.

**Edge cases**

> | `compat::is_valid_version` | True exactly for the strings of FR-002, `json10` and `json11`; `rss091` and the empty string are rejected |
> | Self-closing RSS `<item/>` or Atom `<entry/>` | No entry is produced (#586) |
> | Empty RSS item element after one with a value | The value is overwritten (#585) |

**Success criteria**

> | SC-003 | `test_acceptance_detection_decoding.rs`, `test_self_closing_elements.rs`, `test_channel_image_and_keywords.rs`, `test_acceptance_inheritance_bounds.rs` | pass |

## MODIFIED

### FR-001

Old:

> ### FR-001
>
> WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL decode to
> UTF-8 ([[text-processing/spec]] FR-001, FR-002), detect the format, run the matching parser,
> record the lowercase name of the encoding used, set `bozo` on a decoding problem and, if
> `sanitize_html` is set, sanitize the result.
>
> **Priority**: must

New:

> ### FR-001
>
> WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL check the
> input size (FR-014), decode to UTF-8 ([[text-processing/spec]] FR-001, FR-002), detect the format,
> run the matching parser, record the lowercase name of the encoding used, set `bozo` on a decoding
> problem and, if `sanitize_html` is set, sanitize the result.
>
> **Priority**: must

### FR-002

Old:

> ### FR-002
>
> WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL detect JSON Feed from the
> `version` value (`https://jsonfeed.org/version/1` or `/1.1`); otherwise it SHALL classify by the
> first XML element:
>
> | Root | Condition | Version string |
> |------|-----------|----------------|
> | `rss` | `version="0.90"` | `rss090` |
> | `rss` | `version="0.91"`, Netscape DOCTYPE in the first 512 bytes | `rss091n` |
> | `rss` | `version="0.91"` otherwise | `rss091u` |
> | `rss` | `version="0.92"` | `rss092` |
> | `rss` | `version="2.0"` or no version | `rss20` |
> | `rss` | any other version | unknown (#551) |
> | `RDF` | any namespace | `rss10` |
> | `feed` | `xmlns="http://purl.org/atom/ns#"` | `atom03` |
> | `feed` | anything else | `atom10` |
>
> **Priority**: must

New:

> ### FR-002
>
> WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL detect JSON Feed as
> [[json-feed/spec]] FR-009 describes; otherwise it SHALL classify by the first XML element:
>
> | Root | Condition | Version string |
> |------|-----------|----------------|
> | `rss` | `version="0.90"` | `rss090` |
> | `rss` | `version="0.91"`, Netscape DOCTYPE in the first 512 bytes | `rss091n` |
> | `rss` | `version="0.91"` otherwise | `rss091u` |
> | `rss` | `version="0.92"`, `"0.93"`, `"0.94"` | `rss092`, `rss093`, `rss094` |
> | `rss` | version starting with `2.`, or no version | `rss20` |
> | `rss` | any other value, including an empty one | `rss` |
> | `RDF` | default namespace equals `http://my.netscape.com/rdf/simple/0.9/` (ASCII case-insensitive) | `rss090` |
> | `RDF` | otherwise | `rss10` |
> | `feed` | `xmlns="http://purl.org/atom/ns#"` | `atom03` |
> | `feed` | anything else | `atom10` |
>
> Every `rss` root SHALL be parsed by the RSS 2.0 parser and every `RDF` root by the RSS 1.0 parser.
> The version value alone never sets `bozo`. `detect_format` routes and does not validate.
>
> **Priority**: must

### FR-007

Old:

> ### FR-007
>
> WHEN parsing RSS 0.9x/2.0 THE SYSTEM SHALL map the channel elements `title`, `link`,
> `description` (to `subtitle`), `language`, `pubDate`, `lastBuildDate`, `managingEditor`,
> `webMaster`, `generator`, `ttl`, `docs`, `copyright`, `category`, `image`, `cloud`,
> `textInput`, `skipHours`, `skipDays`, `atom:link`/`atom10:link` (`rel="next"` sets `next_url`)
> and the item elements including `title`, `link`, `guid`, `description`, `pubDate`, `author`,
> `category`, `enclosure`, `comments`, `source`.
>
> **Priority**: must

New:

> ### FR-007
>
> WHEN parsing RSS 0.9x/2.0 THE SYSTEM SHALL map the channel elements `title`, `link`,
> `description` (to `subtitle`), `language`, `pubDate`, `lastBuildDate`, `managingEditor`,
> `webMaster`, `generator`, `ttl`, `docs`, `copyright`, `category`, `image`, `cloud`,
> `textInput`, `skipHours`, `skipDays`, `atom:link`/`atom10:link` (`rel="next"` sets `next_url`)
> and the item elements including `title`, `link`, `guid`, `description`, `pubDate`, `author`,
> `category`, `enclosure`, `comments`, `source`.
>
> `skipdays` holds only the weekday names `Monday` to `Sunday`: input is trimmed and matched ignoring
> ASCII case, stored in that spelling, once each, in first-seen order; other values are dropped
> without `bozo`. A channel `image` without a `url` is ignored without `bozo`, keeps an earlier image
> and does not affect the rest of the feed.
>
> **Priority**: must

### FR-011

Old:

> ### FR-011
>
> WHEN an Atom feed or entry lacks data THE SYSTEM SHALL apply: feed `id` as `link` if there is
> no link; entry `id` as `link` (`guidislink=true`); `published` as `updated`; feed authors
> inherited by entries without authors (RFC 4287 4.1.2).
>
> **Priority**: must

New:

> ### FR-011
>
> WHEN an Atom feed or entry lacks data THE SYSTEM SHALL apply: feed `id` as `link` if there is
> no link; entry `id` as `link` (`guidislink=true`); `published` as `updated`; feed authors (with
> `author`) inherited by entries without authors (RFC 4287 4.1.2), within the size limit of
> [[safety/spec]] FR-010.
>
> **Priority**: must

### FR-012

Old:

> ### FR-012
>
> WHEN parsing RSS 1.0 THE SYSTEM SHALL read `channel`, `item` (`rdf:about` as `id`), `image`
> and `textinput` children of the RDF root.
>
> **Priority**: must

New:

> ### FR-012
>
> WHEN parsing RSS 1.0 or RDF-based RSS 0.90 THE SYSTEM SHALL read `channel`, `item` (`rdf:about`
> as `id`), `image` and `textinput` children of the RDF root. A self-closing `<channel/>` consumes no
> following element (its `rdf:about` still sets the feed `id`).
>
> **Priority**: must

### FR-014

Old:

> ### FR-014
>
> WHEN the input exceeds `max_feed_size_bytes` THE SYSTEM SHALL return
> `Err(FeedError::InvalidFormat)`.
>
> **Priority**: must

New:

> ### FR-014
>
> WHEN the input of `parse`, `parse_with_limits`, `parse_with_options` or `parse_str_with_options`
> exceeds `max_feed_size_bytes` THE SYSTEM SHALL return `Err(FeedError::InvalidFormat)` before
> decoding or detection, including for input of unknown format. The format parsers apply the same
> check, with the same message, to the decoded text.
>
> **Priority**: must

### NFR-MNT-001

Old:

> Parser functions stay under 100 lines.

New:

> Parser functions stay under 100 lines. `parse_itunes_category` does not meet this (#592).

### Data Model: FeedVersion

Old:

> | `FeedVersion` | Closed enum of dialects | see FR-002 |

New:

> | `FeedVersion` | Closed enum of dialects, including `Rss093`, `Rss094` and `RssUnknown` (`rss`) | see FR-002 and [[json-feed/spec]] FR-009 |

### Known: lib.rs

Old:

> - `lib.rs` documents RSS 1.0 detection as requiring the RSS namespace; the code accepts any
>   `RDF` root (#559).

New:

> - `lib.rs` describes JSON Feed detection as a `version` starting with `https://jsonfeed.org`;
>   only the two URLs of [[json-feed/spec]] FR-009 match (#559).

### Known: RSS 0.90

Old:

> - Real RSS 0.90 documents use an `RDF` root and are therefore reported as `rss10`.

New:

> - `<rss version="0.90">` and a versionless `<rss>` report `rss090` and `rss20`; Python
>   feedparser reports `rss` for both (#589).
> - `xml:lang` on the `<rss>` root is ignored (#587).
> - Unresolved entities in Atom text constructs and some RSS media elements set no `bozo`, contrary
>   to FR-006 (#588).
> - Peak memory for feeds with many entries is higher without preallocation (#591).

## REMOVED

**Known #551/#558**

> - #551 unlisted RSS versions; #558 `compat::is_valid_version`.

**Known #574**

> - Every parse reserves capacity for `max_entries` entries (#574).

**Known #577**

> - Input is decoded before the `max_feed_size_bytes` check (#577).

## Deviations

- In RSS 2.0 items `<x/>` is equivalent to `<x></x>` and consumes no sibling; the same holds for the RSS 1.0 channel element (#582, #583 and related elements).
- A channel `image` without a `url` is ignored without `bozo` (#584).
