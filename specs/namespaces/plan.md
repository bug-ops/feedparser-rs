---
aliases:
  - Namespaces Plan
tags:
  - sdd
  - plan
  - namespaces
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Technical Plan: XML Namespace Extensions

## 1. Architecture

On item and entry children the format parsers claim their core elements and hand the rest to
`dispatch_item_namespace` (`parser/item_ns.rs`). Feed and channel children go to
`dispatch_feed_namespace` (`parser/feed_ns.rs`). Both are exhaustive over `ElementNamespace`, built
by `classify` (one rule at every position, `media:*` and `itunes:category` children included), and delegate to a handler
module in `namespace/`: `cc`, `content`, `dublin_core`, `georss`, `media_rss`,
`slash`, `syndication`, `threading`. iTunes and Media RSS element handling for RSS 2.0 and Atom is
shared in `parser/itunes.rs` and `parser/media.rs`.

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `namespace::*::handle_*` | Element text already read | Target struct updated; unknown names ignored | none |
| `dublin_core::handle_{feed,entry}_element`, `content::handle_entry_element`, `media_rss::handle_entry_element` | Same, plus `&ParserLimits` | Collections stay within their limits; extra items dropped | none |
| `namespace::get_namespace_uri` / `get_namespace_prefix` | none | `Some` for the built-in table only | none |

## 3. Testing Strategy

Unit tests per handler and the integration files listed in [[namespaces/spec]].

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Feed and item dispatch drift apart | Support differs by level | Keep the FR-002 matrix and FR-012 current |
