---
aliases:
  - Podcast Plan
tags:
  - sdd
  - plan
  - podcast-namespace
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
---

# Technical Plan: iTunes and Podcast 2.0

## 1. Architecture

iTunes parsing for RSS 2.0 and Atom is shared in `parser/itunes.rs` (Media RSS in `parser/media.rs`).
All Podcast 2.0 parsing is in `parser/rss.rs` (`parse_channel_podcast*`, `parse_item_podcast*`
and element helpers); Atom and RSS 1.0 enter through `handle_channel_podcast` and
`handle_item_podcast`, and elements are matched by namespace (`classify` in `parser/item_ns.rs`, then `ElementNamespace::Podcast`); `parse_podcast_value_content` serves channel and item `value`. Promotion into common fields (author, image, `Entry.image`) runs after the feed or entry is read.

## 2. Data Model

`types/podcast.rs`; boxed `itunes` and `podcast` blocks on `FeedMeta` and `Entry` keep
non-podcast feeds small. Bindings mirror the types (`py/src/types/podcast.rs`, Node `lib.rs`).

## 3. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse_explicit(s)` | none | `Some(true)` or `None` | none |

## 4. Testing Strategy

`test_podcast_namespace.rs`, unit tests in `parser/rss.rs` and `types/podcast.rs`, Python
`test_itunes_flat_keys.py` and `test_bindings.py`, Node `phase3-fields.spec.mjs`.

## 5. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Namespace specification keeps adding tags | Silent gaps | Periodic parity scan |
