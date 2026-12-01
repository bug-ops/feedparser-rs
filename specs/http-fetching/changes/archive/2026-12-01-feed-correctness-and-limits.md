---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: feed-correctness-and-limits (http-fetching)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-007**

> ### FR-007
>
> WHEN a response body is read THE SYSTEM SHALL read at most one byte more than the limit, counted on
> decompressed bytes. For a status below 400 a longer body returns
> `Err(FeedError::Http)` "Response body exceeds the limit of {max} bytes"; for 400 and above the body
> is truncated to the limit so that the status survives. A body of exactly the limit is accepted.
> `parse_url*` use `limits.max_feed_size_bytes`; `FeedHttpClient` defaults to
> `ParserLimits::default().max_feed_size_bytes` (100 MiB) and `with_max_body_size` changes it
> (`usize::MAX` removes the bound).
>
> **Priority**: must

**Edge cases**

> | Small compressed response expanding past the limit | Rejected per FR-007 |
> | Limit of 0 | Any non-empty body is over the limit |

## MODIFIED

### FR-003

Old:

> WHEN the status is 400 or above THE SYSTEM SHALL return `Err(FeedError::Http)`.

New:

> WHEN the status is 400 or above `parse_url*` SHALL return `Err(FeedError::Http)` naming the status,
> also when the body is over the size limit.

### NFR-SEC-002

Old:

> The downloaded body shall be bounded. Not met today (#553).

New:

> The downloaded body is bounded (FR-007).

## REMOVED

**Known #553**

> - The response body is unbounded (#553).

## Deviations

- A 4xx or 5xx response body over the limit is truncated instead of rejected, so the status survives.
