---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: feed-correctness-and-limits (safety)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-010**

> ### FR-010
>
> WHEN a feed-level value would be copied into entries or text constructs THE SYSTEM SHALL apply these
> fixed limits, without `bozo`, whatever `ParserLimits` profile is selected:
>
> | Value | Limit | Over the limit |
> |-------|-------|----------------|
> | `xml:lang`, JSON Feed `language` | 64 bytes | Treated as absent |
> | Base URL | 512 bytes | Previous base stays in effect ([[text-processing/spec]] FR-005) |
> | Feed authors (name, email, URI and avatar; in Atom also `author`) | 2048 bytes in total | No entry inherits authors, `author` or `author_detail`; the feed keeps them |
>
> Entries with their own authors are unaffected. `skipdays` is limited to the seven weekday names
> ([[core-parsing/spec]] FR-007).
>
> **Priority**: must

## MODIFIED

### FR-006 text

Old:

> Collections over a limit are truncated; entry and size overflow behave as in
> [[core-parsing/spec]].

New:

> Collections over a limit are truncated without `bozo`; entry and size overflow behave as in
> [[core-parsing/spec]]. Namespace handlers and the JSON Feed parser apply the per-collection limit
> (`dc_subject`, `itunes.categories` and `itunes.keywords` use `max_tags`; Atom `source` links use
> `max_links_per_entry`). GeoRSS and GML line and polygon points have no count limit (#596).

### NFR-SEC-002

Old:

> `cargo deny check` passes in CI.

New:

> `cargo deny check` passes in CI for the workspace and for `fuzz/Cargo.toml`; Dependabot covers
> both. `libfuzzer-sys` has a crate-specific NCSA licence exception.

### Success criteria

Old:

> `test_adversarial_input.rs` pass; the fuzz targets run without crashes.

New:

> `test_adversarial_input.rs`, `test_acceptance_collection_limits.rs`,
> `test_itunes_category_limit.rs`, `test_element_lang_cap.rs` and
> `test_acceptance_inheritance_bounds.rs` pass; the fuzz targets run without crashes.

### Known #554

Old:

> - FR-006 is not met for several collections (#554).

New:

> - GeoRSS and GML line and polygon points have no count limit (#596).

## REMOVED

**Known #577**

> - Input is decoded before the `max_feed_size_bytes` check (#577).

**Known #578**

> - `fuzz/Cargo.lock` is not covered by Dependabot or `cargo deny` (#578).

## Deviations

- `itunes.categories` and `itunes.keywords` are limited by `max_tags`.
- GeoRSS line and polygon points have no count limit; follow-up #596.
- The base URL limit is 512 bytes and the inherited-author limit applies all or nothing at 2048 bytes.
