---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: feed-text-and-language-fixes (json-feed)

> [!info]
> Merged into the spec. Change set: #594.

## ADDED

**FR-011**

> ### FR-011
>
> WHEN parsing a JSON Feed document THE SYSTEM SHALL stream it, keeping only the members it reads,
> while validating the whole document: invalid JSON anywhere, including in an unread member or past
> the entry limit, gives FR-001. Entries are built while `items` streams, and collections are capped
> as they are read. The last occurrence of a duplicate key wins, and feed `language` and `authors`
> apply to entries (FR-004) even when `items` precedes them.
>
> **Priority**: must

**NFR-PERF-001**

> ### NFR-PERF-001
>
> Unread and mistyped members are not materialized, so they add no memory proportional to their
> size. Extension values are the exception (#606).

## MODIFIED

### Known discrepancies (9)

Old:

> - `id`, `url`, `external_url` and date strings are not truncated.
> - The parser builds a full `serde_json::Value` tree of the document (#594).

New:

> - Item `id`, `url`, `external_url`, `image`, `banner_image`, date strings and tags, and the feed
>   `feed_url`, are copied without applying `max_text_length` (#607).
> - Extension values are materialized in full before the size and count caps of FR-007 apply (#606).

## Deviations

None.
