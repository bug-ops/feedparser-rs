---
aliases:
  - JSON Feed
  - JSON Feed Extension Objects
tags:
  - sdd
  - spec
  - json-feed
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: JSON Feed

## 1. Overview

Parse JSON Feed 1.0 and 1.1 into the common model and capture spec-sanctioned `_` custom
objects without interpreting them.

### Out of Scope

Interpreting any specific extension; relative URL resolution (`resolve_relative_uris` is
ignored because JSON Feed has no base mechanism); serialization.

## 2. User Stories

### US-001: Same model as XML feeds

AS A consumer I WANT JSON Feed mapped to the common types SO THAT my code is format-agnostic.

### US-002: Read custom extensions

AS A consumer of a podcast-oriented JSON Feed I WANT the raw `_cast` or `_explicit` values SO
THAT I can use vendor metadata without library support for each vendor.

```
GIVEN a feed with "_cast": {...} and an item with "_explicit": true
WHEN parsed
THEN feed.json_extensions["_cast"] and entry.json_extensions["_explicit"] hold the raw values
```

## 3. Functional Requirements

### FR-001

WHEN the document is not valid JSON THE SYSTEM SHALL return an empty feed with `bozo=true`.

**Priority**: must

### FR-002

WHEN parsing feed fields THE SYSTEM SHALL map: `title`; `home_page_url` to `link`; `feed_url`
to a `self` link; `description` to `subtitle`; `icon`; `favicon` to `logo`; `authors` or legacy
`author`; `language` (up to 64 bytes); `expired: true` to `ttl="0"`; `next_url`; `hubs` to `hub` links.

**Priority**: must

### FR-003

WHEN parsing items THE SYSTEM SHALL map: `id`; `url` to `link`; `external_url` to
`external_url` and a `related` link; `title`; `content_html` and `content_text` to content
blocks typed `text/html` and `text/plain`; `summary`; `image` to an `enclosure` link;
`banner_image` to a `banner` link; `date_published`, `date_modified` (parsed and raw);
`attachments` to enclosures; `tags`; `authors`/`author`; `language`.

**Priority**: must

### FR-004

WHEN an item has no authors THE SYSTEM SHALL inherit the feed authors, within the size limit of
[[safety/spec]] FR-010; WHEN an item has no `language` it SHALL use the feed language for its text
constructs. A feed or item `language` longer than 64 bytes is treated as absent.

**Priority**: must

### FR-005

WHEN titles, descriptions and summaries are stored THE SYSTEM SHALL type them as HTML so that
sanitization applies even though the format declares them plain text.

**Priority**: must

### FR-006

WHEN a feed root or item key is `_` followed by an alphabetic character THE SYSTEM SHALL
capture its raw value in `json_extensions` of that scope. `_`, `_1foo` and `__x` are ignored.

**Priority**: must

### FR-007

WHEN a scope exceeds `max_json_extensions`, or a value's serialized size exceeds
`max_text_length`, THE SYSTEM SHALL drop the excess key or value without setting `bozo`.

**Priority**: must

### FR-008

WHEN the item count exceeds `max_entries` THE SYSTEM SHALL stop and set `bozo`.

**Priority**: must

### FR-009

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL scan it, without building a
document tree and without a size cap of its own, for the top-level `version` key. The last value
read before the scan ends or meets its first syntax error decides: `https://jsonfeed.org/version/1`
gives `json10`, `https://jsonfeed.org/version/1.1` gives `json11`; no value, a non-string value or
any other string gives an unknown format. Escaped spellings of the key and URL match. Detection does
not validate: trailing or malformed content does not change the result, and the parser reports it
with `bozo` (FR-001).

**Priority**: must

### FR-010

WHEN collections are filled THE SYSTEM SHALL truncate each at its own limit without `bozo`: authors
`max_authors`, tags `max_tags`, feed links `max_links_per_feed`, entry links
`max_links_per_entry`, content `max_content_blocks`, attachments `max_enclosures`.

**Priority**: must

### FR-011

WHEN parsing a JSON Feed document THE SYSTEM SHALL stream it, keeping only the members it reads,
while validating the whole document: invalid JSON anywhere, including in an unread member or past
the entry limit, gives FR-001. Entries are built while `items` streams, and collections are capped
as they are read. The last occurrence of a duplicate key wins, and feed `language` and `authors`
apply to entries (FR-004) even when `items` precedes them.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

Extension presence, absence or dropping never sets `bozo`.

### NFR-SEC-001

Extension values are opaque and are not HTML-sanitized.

### NFR-PERF-001

Unread and mistyped members are not materialized, so they add no memory proportional to their
size. Extension values are the exception (#606).

## 5. Data Model

| Entity | Type |
|--------|------|
| `FeedMeta::json_extensions` | `HashMap<String, serde_json::Value>`, key includes the `_` |
| `Entry::json_extensions` | same, per entry |

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Extension value is a scalar, array or null | Captured as is |
| Same key at feed and item level | Kept separately |
| Nesting inside a value | Bounded by `serde_json`'s recursion limit during deserialization |
| Custom objects inside `authors`, `attachments`, `hubs` | Not captured (known limitation, `TODO(critic)` in `parser/json.rs`) |
| Unparseable date | Parsed value absent, raw string kept, no `bozo` |
| Truncated or malformed JSON after a valid `version` | Reported as JSON Feed by detection; parsing gives `bozo`, "JSON parse error: ...", no entries |
| Input over `max_feed_size_bytes` | `Err(InvalidFormat)` ([[core-parsing/spec]] FR-014) |

## 7. Success Criteria

| ID | Metric | Target |
|----|--------|--------|
| SC-001 | JSON Feed fixtures in `tests/fixtures/json/` | parse as expected |
| SC-002 | `test_acceptance_detection_decoding.rs`, `test_acceptance_collection_limits.rs`, `test_acceptance_inheritance_bounds.rs` | pass |

## 8. Agent Boundaries

### Always
- Bound new collections with `ParserLimits`.

### Ask First
- Changing the extension value type or capturing nested scopes.

### Never
- Special-case a vendor extension.

## 9. Known Discrepancies and Open Items

- Item `id`, `url`, `external_url`, `image`, `banner_image`, date strings and tags, and the feed
  `feed_url`, are copied without applying `max_text_length` (#607).
- Extension values are materialized in full before the size and count caps of FR-007 apply (#606).
- Decoding follows [[text-processing/spec]] FR-001 and FR-002: a header charset is ignored for
  JSON bodies, and JSON content is never read as an XML declaration.
- Resolved from the former draft 003: value type is `serde_json::Value`; near-miss keys are
  ignored; a dedicated `max_json_extensions` limit exists; no extra nesting check; oversized
  values are excluded, not truncated. The draft excluded bindings; both bindings expose
  `json_extensions` today.

## See Also

- [[MOC-specs]]
- [[safety/spec]]
