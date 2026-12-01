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

WHEN `parse`, `parse_with_limits` or `parse_with_options` is called THE SYSTEM SHALL decode to
UTF-8 ([[text-processing/spec]] FR-001, FR-002), detect the format, run the matching parser,
record the lowercase name of the encoding used, set `bozo` on a decoding problem and, if
`sanitize_html` is set, sanitize the result.

**Priority**: must

### FR-002

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL detect JSON Feed from the
`version` value (`https://jsonfeed.org/version/1` or `/1.1`); otherwise it SHALL classify by the
first XML element:

| Root | Condition | Version string |
|------|-----------|----------------|
| `rss` | `version="0.90"` | `rss090` |
| `rss` | `version="0.91"`, Netscape DOCTYPE in the first 512 bytes | `rss091n` |
| `rss` | `version="0.91"` otherwise | `rss091u` |
| `rss` | `version="0.92"` | `rss092` |
| `rss` | `version="2.0"` or no version | `rss20` |
| `rss` | any other version | unknown (#551) |
| `RDF` | any namespace | `rss10` |
| `feed` | `xmlns="http://purl.org/atom/ns#"` | `atom03` |
| `feed` | anything else | `atom10` |

**Priority**: must

### FR-003

WHEN the format is unknown THE SYSTEM SHALL return `Ok` with `version=""`, `bozo=true`,
`bozo_exception="Feed format not recognized"` and no entries.

**Priority**: must

### FR-004

WHEN XML is malformed or truncated THE SYSTEM SHALL keep the data read so far and set `bozo`.

**Priority**: must

### FR-005

WHEN a single channel field, item or entry fails to parse THE SYSTEM SHALL set `bozo`, skip to
its closing tag and continue with siblings.

**Priority**: must

### FR-006

WHEN an unknown named entity or invalid character reference is found THE SYSTEM SHALL keep it
literally and set `bozo`. Only the five XML predefined entities and numeric references are
resolved; DTD-declared entities are never expanded.

**Priority**: must

### FR-007

WHEN parsing RSS 0.9x/2.0 THE SYSTEM SHALL map the channel elements `title`, `link`,
`description` (to `subtitle`), `language`, `pubDate`, `lastBuildDate`, `managingEditor`,
`webMaster`, `generator`, `ttl`, `docs`, `copyright`, `category`, `image`, `cloud`,
`textInput`, `skipHours`, `skipDays`, `atom:link`/`atom10:link` (`rel="next"` sets `next_url`)
and the item elements including `title`, `link`, `guid`, `description`, `pubDate`, `author`,
`category`, `enclosure`, `comments`, `source`.

**Priority**: must

### FR-008

WHEN an RSS item has a `guid` THE SYSTEM SHALL set `id`; `isPermaLink` defaults to true; a
permalink `guid` supplies `link` when there is no `link` element; `guidislink` is true only for
a permalink `guid` without an explicit `link`.

**Priority**: must

### FR-009

WHEN an RSS item has `pubDate` and no update date THE SYSTEM SHALL copy it to `updated`; WHEN an
item has content but no summary THE SYSTEM SHALL use the first content block as the summary.

**Priority**: must

### FR-010

WHEN parsing Atom 0.3/1.0 THE SYSTEM SHALL map `title`, `subtitle`/`tagline`, `summary`,
`content`, `id`, `link`, `category`, `author`, `contributor`, `generator`, `icon`, `logo`,
`rights`/`copyright`, `updated`/`modified`, `published`/`issued`, `created`, `source`,
honouring `type` on text constructs (text, html, xhtml), `xml:lang` and `xml:base`.

**Priority**: must

### FR-011

WHEN an Atom feed or entry lacks data THE SYSTEM SHALL apply: feed `id` as `link` if there is
no link; entry `id` as `link` (`guidislink=true`); `published` as `updated`; feed authors
inherited by entries without authors (RFC 4287 4.1.2).

**Priority**: must

### FR-012

WHEN parsing RSS 1.0 THE SYSTEM SHALL read `channel`, `item` (`rdf:about` as `id`), `image`
and `textinput` children of the RDF root.

**Priority**: must

### FR-013

WHEN the entry count exceeds `max_entries` THE SYSTEM SHALL drop the excess and set `bozo`.

**Priority**: must

### FR-014

WHEN the input exceeds `max_feed_size_bytes` THE SYSTEM SHALL return
`Err(FeedError::InvalidFormat)`.

**Priority**: must

### FR-015

WHEN an RSS channel `pubDate` or `lastBuildDate` cannot be parsed THE SYSTEM SHALL set `bozo`
and keep the raw string. Unparseable item and Atom dates do not set `bozo`; the parsed value is
absent and the raw `*_str` string is kept.

**Priority**: should

## 4. Non-Functional Requirements

### NFR-REL-001

No feed input may cause a panic. `clippy::string_slice` and `clippy::unreachable` are denied
workspace-wide.

### NFR-MNT-001

Parser functions stay under 100 lines.

### NFR-PERF-001

[NEEDS CLARIFICATION: no throughput or memory target is defined; criterion benches exist in
`crates/feedparser-rs-core/benches/`.]

## 5. Data Model

| Entity | Description | Key attributes |
|--------|-------------|----------------|
| `ParsedFeed` | Parse result | `feed`, `entries`, `bozo`, `bozo_exception`, `encoding`, `version`, `namespaces`, `status`, `href`, `etag`, `modified`, `headers` (feature `http`) |
| `FeedMeta` | Feed-level metadata | titles with `*_detail`, links, people, dates with `*_str`, tags, image/icon/logo, RSS channel extras, namespace data |
| `Entry` | One item | `id`, texts, `content`, links, enclosures, dates with `*_str`, people, tags, `source`, namespace data |
| `FeedVersion` | Closed enum of dialects | see FR-002 |
| `Url`, `MimeType`, `Email` | String newtypes without validation | |

Dates are `jiff::Timestamp` (UTC).

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Empty input or HTML page | FR-003 |
| `<rss>` without `<channel>` before end of file | `bozo`, "Feed is truncated or has unclosed XML elements" |
| Bytes invalid in, or contradicting, the declared encoding | Data extracted where possible, `bozo` set ([[text-processing/spec]] FR-002) |
| Nesting beyond `max_nesting_depth` | The affected element is abandoned and `bozo` set |
| Attribute errors in an RSS element | Remaining attributes used, `bozo` set |
| Namespace declarations over `max_namespaces` | Extra ones dropped, `bozo` set |
| `bozo` raised several times | Not uniformly first-wins; some later messages replace earlier ones |

## 7. Success Criteria

| ID | Metric | Target |
|----|--------|--------|
| SC-001 | Workspace tests and doctests | pass |
| SC-002 | Well-formed fixtures in `tests/fixtures/` | `bozo=false` |

## 8. Agent Boundaries

### Always
- Add happy-path, bozo and limit tests for parser changes.

### Ask First
- Changing public types or version strings.

### Never
- Return `Err` or panic for merely malformed content.

## 9. Known Discrepancies and Open Items

- `lib.rs` documents RSS 1.0 detection as requiring the RSS namespace; the code accepts any
  `RDF` root (#559).
- Real RSS 0.90 documents use an `RDF` root and are therefore reported as `rss10`.
- `parse_json_feed` (crate-internal path) returns `Err` for a missing `version`; unreachable
  through `parse`, which classifies such input as unknown.
- #551 unlisted RSS versions; #558 `compat::is_valid_version`.
- The element form is passed to parser helpers as `is_empty: bool` (#562).
- Every parse reserves capacity for `max_entries` entries (#574).
- Input is decoded before the `max_feed_size_bytes` check (#577).

## See Also

- [[MOC-specs]]
- [[safety/spec]]
