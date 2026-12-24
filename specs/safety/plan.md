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
- `util/tag_bounds.rs`: linear byte scan for the per-tag attribute and `<html>` tag bounds (FR-005),
  run before `html5ever` reads a fragment.
- `util/url_scheme.rs`: URL scheme scrub, run on every result before sanitization (#683).
- `util/ssrf.rs`: URL, IP and domain rules, shared by `util/base_url.rs`, `http/validation.rs`
  and `http/resolver.rs`.
- `fuzz/`: standalone crate depending on the core crate without default features; per-target seeds in
  `fuzz/seeds/<target>/`, shared fixtures as extra corpus.

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Nesting guard | Linear pre-scan mirroring HTML auto-closing | Avoid expensive tree building on hostile markup |
| Serialization cost | Exact count on the tree `html5ever` builds | A hand-written model of the tree builder was not provably an upper bound |
| Tag bounds | Follow every `<` before a letter, merged by tokenizer state | Which `<` opens a tag depends on the tree builder, so the count errs upwards |
| URL scrub | One post-parse pass taking every result type apart without `..` | A new field does not compile until classified |

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `util::sanitize::sanitize_html(s)` | none | Allow-listed HTML; escaped text, no tag, when a FR-005 guard trips | none |
| `util::tag_bounds::within_tag_bounds(input)` (crate-private) | none | `false` past 1024 attributes on a tag or 16 `<html>` start tags (FR-005); linear in the input | none |
| `util::url_scheme::scrub_feed_urls(feed)` (crate-private) | none | Unacceptable URL fields emptied (FR-009) | none |
| `util::html_cost::within_serializer_budget(input)` (crate-private) | Nesting guard passed | `false` when the field is over a budget of FR-005 or FR-018 | none |
| `util::sanitize::sanitize_feed(feed, limits)` | none | FR-001 fields sanitized in place | Calling twice is not specified |
| `util::sanitize::sanitize_feed_keeping_blocks(feed, limits)` | `feed` parsed with `sanitize_html` off; already sanitized input is safe but has lost its block tags | As `sanitize_feed`, keeping `UNWRAPPED_BLOCKS` (FR-023); no script, style, event handler or `action` survives | none, no panic |
| `util::sanitize::UNWRAPPED_BLOCKS` | none | 21 lowercase names, disjoint from `SAFE_TAGS` | none |
| `decode_entities`, `strip_tags` | none | Entities decoded; all tags removed (`strip_tags` applies the FR-005 guards) | none |
| `util::is_safe_url(url)` | none | `true` only if SSRF validation passes; no DNS lookup | none |
| `fuzz_parse_with_content_type(data, content_type)` (hidden, only with `cfg(fuzzing)`) | none | `parse_with_content_type` with default options | none |
| `ParserLimits::check_*` | none | `Err(LimitError)` past the limit (`check_collection_size` errs when already at it) | none |

Formalized kernel (#748). The Lean model, statements and proofs are in `formal/`; the Charon and
Aeneas refinement is in `formal/Extracted/`.

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `classify_v4(u32)`, `classify_v6(u128)` (private) | none | The most specific blocking registry row, or `None` when allowed (FR-019); total, never panics; an embedded IPv4 address decides for the forms of FR-019 clause 3 | none |
| `filter_safe_addrs(addrs)` (private) | none | Exactly the addresses FR-019 allows, in order (FR-021) | none |

## 3. Testing Strategy

The integration files listed in [[safety/spec]], unit tests in the modules, a property test that
compares the cost sink with a `markup5ever_rcdom` tree, one that compares the attribute count with
the `html5ever` tokenizer, and the fuzz targets.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| New field forgotten in `sanitize_feed` | Script injection | Boundary rule in the spec |
| New IANA ranges | SSRF gap | Periodic review |
