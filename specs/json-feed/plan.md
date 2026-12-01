---
aliases:
  - JSON Feed Plan
tags:
  - sdd
  - plan
  - json-feed
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Technical Plan: JSON Feed

## 1. Architecture

`parser/detect.rs` reads the version with a streaming `serde` visitor. `parser/json/project.rs`
streams the document into a pruned `serde_json::Value` of the read feed members and builds each
entry with `parse_item` (identity, text, media and dates, authors, tags, extensions, language) as
`items` is read. `parser/json.rs` then runs `parse_feed_metadata` and applies the feed language and
authors to entries. Link order is significant because identity and media links share one cap.

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Size check for extension values | Counting writer that aborts at the limit | No allocation proportional to hostile input |
| Detection | Streaming probe of the top-level `version`, no end-of-input check | No document tree; routing is not validation |
| Value type | `serde_json::Value` | Opaque capture without a wrapper |
| Document reading | Validating projection through `deserialize_any`, not `IgnoredAny` | Skipped values get the same checks as a full read |
| Hub filter | One `hub_url` predicate for projection and metadata | The cap and the consumer cannot drift |

## 2. Testing Strategy

Unit tests in `parser/json.rs` and `parser/json/project.rs`, `integration_tests.rs`, fixtures under `tests/fixtures/json/`,
`crates/feedparser-rs-py/tests/test_json_extensions.py`, Node `phase3-fields.spec.mjs`.

## 3. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| JSON path of `parse_with_options` | Format detected as JSON Feed | `Ok`; `bozo` on invalid JSON or entry overflow; `Err(InvalidFormat)` over the size limit | Which extension keys survive the count cap depends on map iteration order |

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Extension values materialized before caps apply | Memory use up to a multiple of input size | `max_feed_size_bytes`; #606 |
