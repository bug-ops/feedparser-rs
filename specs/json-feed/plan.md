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
entry with `parse_item` (identity, text, media and dates, authors, tags, language) as
`items` is read. `parser/json.rs` then runs `parse_feed_metadata` and applies the feed language and
authors to entries. Link order is significant because identity and media links share one cap.

The projection also applies `max_text_length` to every copied string, and
`parser/json/extensions.rs` captures extension values under size, node and count budgets.

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Bounds on extension values | Streaming capture with a serialized-size and node budget; values are moved, not cloned | Dropped values are never materialized |
| Node bound | `max(1024, max_text_length / size_of::<Value>())` | A parsed node costs far more than its serialized bytes |
| String limit | Applied once, in the projection | No redundant checks downstream |
| Detection | Streaming probe of the top-level `version`, no end-of-input check | No document tree; routing is not validation |
| Value type | `serde_json::Value` | Opaque capture without a wrapper |
| Document reading | Validating projection through `deserialize_any`, not `IgnoredAny` | Skipped values get the same checks as a full read |
| Hub filter | One `hub_url` predicate for projection and metadata | The cap and the consumer cannot drift |

## 2. Testing Strategy

Unit tests in `parser/json.rs` and `parser/json/project.rs` and `parser/json/extensions.rs`, `test_json_extension_memory.rs`
(heap bound with `dhat`), `integration_tests.rs`, fixtures under `tests/fixtures/json/`,
`crates/feedparser-rs-py/tests/test_json_extensions.py`, Node `phase3-fields.spec.mjs`.

## 3. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| JSON path of `parse_with_options` | Format detected as JSON Feed | `Ok`; `bozo` on invalid JSON or entry overflow; `Err(InvalidFormat)` over the size limit | None; the count cap keeps the alphabetically first keys and the budget admits values in document order (spec FR-007) |

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Many within-bound extension values | Retained memory grows with input size | Per-document `max_json_extension_memory_bytes` (spec FR-007); `max_feed_size_bytes` |
