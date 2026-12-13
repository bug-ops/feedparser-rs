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
`dispatch_item_namespace` (`parser/item_ns.rs`, exhaustive over `ItemNamespace`). At feed level
the format parsers recognize the tag (`is_*_tag` helpers in `parser/common.rs`) and delegate to a
handler module in `namespace/`: `cc`, `content`, `dublin_core`, `georss`, `media_rss`,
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
| Feed-level dispatch drifts apart (#723) | Support differs by format | Keep the FR-002 matrix current |
