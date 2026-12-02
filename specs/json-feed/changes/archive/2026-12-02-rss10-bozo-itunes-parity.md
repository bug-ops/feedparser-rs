---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: rss10-bozo-itunes-parity (json-feed)

> [!info]
> Merged into the spec. Change set: #623.

## ADDED

- FR-013: `_`-prefixed members inside `authors[]`, `attachments[]` and `hubs[]` objects are captured in the new public field `json_extensions` of `Person`, `Enclosure` and `Link`, under the FR-006 key rule and the FR-007 caps and shared per-document budget (#623).

## MODIFIED

- FR-004: feed-author extensions are not copied to entries that inherit the feed authors (bounds amplification: one feed author would otherwise be duplicated into every entry).
- FR-007: the count cap also applies per nested object; the budget is shared with feed and entry extensions.
- Data model: `Person::json_extensions`, `Enclosure::json_extensions`, `Link::json_extensions` added.
- Edge case "Custom objects inside authors, attachments, hubs: not captured" replaced; Known Discrepancies #623 entry removed. Task T011 ticked.

## Deviations

- None.
