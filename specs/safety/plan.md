---
aliases:
  - Safety Plan
tags:
  - sdd
  - plan
  - security
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Technical Plan: Sanitization, Limits, URL Safety

## 1. Architecture

- `options.rs`, `limits.rs`: configuration. Fixed limits for inherited values are crate-private
  constants in `parser/common.rs` and `util/base_url.rs`.
- `util/sanitize.rs`: `ammonia` builder and `sanitize_feed`, run once after parsing.
- `util/html_cost.rs`: serialization cost pre-flight, a counting `html5ever` tree sink (#684).
- `util/url_scheme.rs`: URL scheme scrub, run on every result before sanitization (#683).
- `util/ssrf.rs`: URL, IP and domain rules, shared by `util/base_url.rs`, `http/validation.rs`
  and `http/resolver.rs`.
- `fuzz/`: standalone crate depending on the core crate without default features; date seeds in
  `fuzz/seeds/`, shared fixtures as extra corpus.

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Nesting guard | Linear pre-scan mirroring HTML auto-closing | Avoid expensive tree building on hostile markup |
| Serialization cost | Exact count on the tree `html5ever` builds | A hand-written model of the tree builder was not provably an upper bound |
| URL scrub | One post-parse pass taking every result type apart without `..` | A new field does not compile until classified (exceptions: #727) |

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `util::sanitize::sanitize_html(s)` | none | Allow-listed HTML; escaped text, no tag, when a FR-005 guard trips | none |
| `util::url_scheme::scrub_feed_urls(feed)` (crate-private) | none | Unacceptable URL fields emptied (FR-009) | none |
| `util::html_cost::within_serializer_budget(input)` (crate-private) | Nesting guard passed | `false` exactly when the serialization cost exceeds the budget | none |
| `util::sanitize::sanitize_feed(feed, limits)` | none | FR-001 fields sanitized in place | Calling twice is not specified |
| `decode_entities`, `strip_tags` | none | Entities decoded; all tags removed (`strip_tags` applies the FR-005 guards) | none |
| `util::is_safe_url(url)` | none | `true` only if SSRF validation passes; no DNS lookup | none |
| `fuzz_parse_with_content_type(data, content_type)` (hidden, only with `cfg(fuzzing)`) | none | `parse_with_content_type` with default options | none |
| `ParserLimits::check_*` | none | `Err(LimitError)` past the limit (`check_collection_size` errs when already at it) | none |

## 3. Testing Strategy

The integration files listed in [[safety/spec]], unit tests in the modules, a property test that
compares the cost sink with a `markup5ever_rcdom` tree, and the fuzz targets.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| New field forgotten in `sanitize_feed` | Script injection | Boundary rule in the spec |
| New IANA ranges | SSRF gap | Periodic review |
