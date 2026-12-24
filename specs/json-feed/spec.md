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

Interpreting any specific extension; a base declared inside the document (JSON Feed has none);
serialization.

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

WHEN parsing items THE SYSTEM SHALL map: `id` (FR-014); `url` to `link`; `external_url` to
`external_url` and a `related` link; `title`; `content_html` and `content_text` to content
blocks typed `text/html` and `text/plain`; `summary`; `image` to an `enclosure` link (`image/*`) and, when non-blank (trimmed), to `Entry.image` (#635);
`banner_image` to a `banner` link; `date_published`, `date_modified` (parsed and raw);
`attachments` to enclosures; `tags`; `authors`/`author`; `language`.

**Priority**: must

### FR-004

WHEN an item has no authors THE SYSTEM SHALL inherit the feed authors, within the size limit of
[[safety/spec]] FR-010; WHEN an item has no `language` it SHALL use the feed language for its text
constructs. A feed or item `language` longer than 64 bytes is treated as absent. Inherited authors carry no
`json_extensions`, which bounds the amplification of one feed author across all entries (FR-013).

**Priority**: must

### FR-005

WHEN titles, descriptions and summaries are stored THE SYSTEM SHALL type them `text/plain`, as
the format declares them, and return them verbatim: they are not sanitized and consumers must
escape them ([[safety/spec]] FR-016, #694).

**Priority**: must

### FR-006

WHEN a feed root or item key is `_` followed by an alphabetic character THE SYSTEM SHALL
capture its raw value in `json_extensions` of that scope. `_`, `_1foo` and `__x` are ignored.

**Priority**: must

### FR-007

WHEN capturing extensions THE SYSTEM SHALL apply these bounds while the document streams, without
setting `bozo`:

- A scope keeps at most `max_json_extensions` values; past the cap the alphabetically first keys
  survive.
- A value is dropped when its compact serialization exceeds `max_text_length` bytes.
- A value is dropped when its weighted node count exceeds `max(1024, max_text_length /
  size_of::<Value>())`, `Value` being `serde_json::Value`. Every scalar, array and object counts one
  node; an object member adds weight for its key and map slot: 20 further nodes for the first member
  of an object and 4 for each later one. With default limits the cap is 327680 nodes on 64-bit
  targets.
- A key longer than `max_text_length` bytes drops the extension.
- A value is not built past either bound; the rest of it is still validated (FR-011).
- For duplicate keys the last occurrence wins, so a later over-bound value removes the key. A key
  that the count cap rejected or evicted earlier is not restored in that case, so a scope may then
  hold fewer than `max_json_extensions` values. Every occurrence of a duplicate nested key counts
  against the size and node bounds.
- All captured extensions of one document share the budget `max_json_extension_memory_bytes`
  (32 MiB default, 4 MiB strict, 256 MiB permissive), an estimate of the memory they hold: keys,
  strings, weighted nodes and one map slot per extension. Values are admitted in document order,
  root extensions after `items` last; a value that does not fit in what is left is dropped and a
  smaller later one may still fit. A value that is discarded again gives its share back: a
  replaced duplicate key, an extension evicted by the count cap and extensions of an `items` array
  that a later duplicate `items` replaces. The surviving keys of a full scope stay the
  alphabetically first ones whatever the budget. A single value can need about twice
  `max_text_length`, so raise both limits together.

**Priority**: must

### FR-008

WHEN the item count exceeds `max_entries` THE SYSTEM SHALL stop and set `bozo`.

**Priority**: must

### FR-009

WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL scan it, without building a
document tree and without a size cap of its own, for the top-level members `version`, `feed_url`,
`items`, `title` and `home_page_url`, keeping what was read before the first syntax error.

- `version` `https://jsonfeed.org/version/1` gives `json10`, `https://jsonfeed.org/version/1.1` gives
  `json11` (last occurrence wins; escaped spellings match).
- Without such a `version` the document is a JSON Feed of unknown version when it has `feed_url`, or
  `items` together with `title` or `home_page_url` (#672).
- Anything else is an unrecognized format; a generic `items` member alone is not enough.

`detect_format` returns the empty string for every input without a known version. Detection does not
validate: trailing or malformed content does not change the result, and the parser reports it with
`bozo` (FR-001).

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

### FR-012

WHEN a JSON string is copied into the result THE SYSTEM SHALL apply `max_text_length` once, while
reading, without setting `bozo`:

- Free text is truncated: titles, description, summary, `content_html`, `content_text`, tags,
  author names and attachment titles.
- Identifiers, URLs (hubs and `feed_url` included), dates, MIME and hub types and language tags
  longer than the limit are dropped, as if absent.
- `version` is exempt, so a tight limit cannot reject a valid feed; it is cut to 64 bytes at a character boundary
  (visible in the unknown-version `bozo_exception`).

Truncation counts bytes and cuts at a character boundary, so a truncated string never exceeds the
limit ([[text-processing/spec]] FR-006).

**Priority**: must

### FR-013

WHEN an object inside `authors[]`, `attachments[]` or `hubs[]` has `_`-prefixed members THE SYSTEM
SHALL capture them under the key rule of FR-006 in the new public field `json_extensions` of
`Person`, `Enclosure` and `Link` respectively, within the caps and the shared per-document memory
budget of FR-007 (the count cap applies per object). Extensions of feed authors are not copied to
entries that inherit them (FR-004) (#623).

**Priority**: must

### FR-014

WHEN an item `id` is a string THE SYSTEM SHALL keep it. WHEN it is a number THE SYSTEM SHALL keep its
literal text as written (`1e15`, `1.10`, integers beyond `u64`), without `bozo` (#675). WHEN it is
`null`, or a string or number literal over `max_text_length`, THE SYSTEM SHALL read it as absent without
`bozo`. WHEN it is a bool, array or object THE SYSTEM SHALL set `id` to `None` and `bozo` with
"JSON Feed item id has an unsupported type" (#665). A number outside the `f64` range is kept as
written too, without `bozo`, and later items are kept (#688).

**Priority**: must

### FR-015

WHEN a JSON Feed document is truncated or corrupted after the `version` member THE SYSTEM SHALL
keep the metadata and the complete leading items read so far, set `bozo` with a "JSON parse error"
message (set last, so it wins), report version `Unknown` when `version` was not yet read, and still
apply the limits (#664). Through `parse` this needs the document to be recognized from the members
read before the damage (FR-009). FR-001 holds only when nothing was read.

**Priority**: must

### FR-016

WHEN a document recognized as JSON Feed has no `version` member, or it is `null`, THE SYSTEM SHALL
return `Ok` with version unknown, `bozo` and "Missing version field"; when the member is present and
not a string the reason is "JSON Feed version is not a string"; an unknown string gives the
unknown-version reason. The parsed data is kept in every case.

**Priority**: must

### FR-017

WHEN a `home_page_url`, `feed_url`, item `url`, `external_url`, `image`, `banner_image`, hub or
attachment URL has an unacceptable scheme ([[safety/spec]] FR-009) THE SYSTEM SHALL treat it as
absent: no link or enclosure is stored, and a rejected hub or attachment does not count against its
collection limit (#683).

**Priority**: must

### FR-018

WHEN a fetched JSON Feed is parsed with `resolve_relative_uris` true THE SYSTEM SHALL resolve its
relative URLs against the document base as [[text-processing/spec]] FR-005 describes (#760). Input
without a document base keeps them as written.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

Extension presence, absence or dropping never sets `bozo`.

### NFR-SEC-001

Extension values are opaque and are not HTML-sanitized.

### NFR-PERF-001

Unread and mistyped members and dropped extension values are not materialized, so they add no
memory proportional to their size. Values that are kept are bounded one by one and together by
the per-document memory budget (FR-007).

## 5. Data Model

| Entity | Type |
|--------|------|
| `FeedMeta::json_extensions` | `HashMap<String, serde_json::Value>`, key includes the `_` |
| `Entry::json_extensions` | same, per entry |
| `Person::json_extensions`, `Enclosure::json_extensions`, `Link::json_extensions` | same, per author, attachment and hub object (FR-013) |

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Extension value is a scalar, array or null | Captured as is |
| Same key at feed and item level | Kept separately |
| Nesting inside a value | Bounded by `serde_json`'s recursion limit during deserialization |
| Dense value within the size bound but over the node bound | Dropped, no `bozo` (FR-007) |
| Kept extensions exhaust `max_json_extension_memory_bytes` | Later values that do not fit are dropped, no `bozo` (FR-007) |
| `id` or `url` over `max_text_length` | Field absent, item kept (FR-012) |
| Numeric `id` | Kept as written (FR-014) |
| `{"items": []}` without `version`, `title` or `home_page_url` | Unrecognized format |
| `{"feed_url": "u"}` | JSON Feed of unknown version, `bozo` (FR-016) |
| `id` is `null` | Absent, no `bozo` (FR-014) |
| `id` is bool, array or object | `id` None, `bozo` (FR-014) |
| Custom `_` members inside `authors`, `attachments`, `hubs` | Captured in the object's `json_extensions` (FR-013); not copied to inheriting entries |
| Unparseable date | Parsed value absent, raw string kept, no `bozo` |
| Truncated or malformed JSON after a valid `version` | Reported as JSON Feed by detection; parsing gives `bozo` "JSON parse error: ..." with the metadata and complete leading items kept (FR-015) |
| Input over `max_feed_size_bytes` | `Err(InvalidFormat)` ([[core-parsing/spec]] FR-014) |

## 7. Success Criteria

| ID | Metric | Target |
|----|--------|--------|
| SC-001 | JSON Feed fixtures in `tests/fixtures/json/` | parse as expected |
| SC-002 | `test_acceptance_detection_decoding.rs`, `test_acceptance_collection_limits.rs`, `test_acceptance_inheritance_bounds.rs`, `test_json_extension_memory.rs`, `test_json_nested_extensions.rs`, `test_664_json_truncated.rs`, `test_665_json_numeric_id.rs`, `test_672_json_shape_detection.rs`, `test_675_json_id_literal.rs`, `test_688_json_huge_id.rs` | pass |

## 8. Agent Boundaries

### Always
- Bound new collections with `ParserLimits`.

### Ask First
- Changing the extension value type or capturing nested scopes.

### Never
- Special-case a vendor extension.

## 9. Known Discrepancies and Open Items

- The memory estimate is about 1.4 times too low for very short strings (#617).
- Decoding follows [[text-processing/spec]] FR-001 and FR-002: a header charset is ignored for
  JSON bodies, and JSON content is never read as an XML declaration.
- Resolved from the former draft 003: value type is `serde_json::Value`; near-miss keys are
  ignored; a dedicated `max_json_extensions` limit exists; no extra nesting check; oversized
  values are excluded, not truncated (a node bound was added by #606). The draft excluded bindings; both bindings expose
  `json_extensions` today.

## See Also

- [[MOC-specs]]
- [[safety/spec]]
