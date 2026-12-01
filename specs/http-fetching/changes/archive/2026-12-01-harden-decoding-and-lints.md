---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: harden-decoding-and-lints (http-fetching)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

None.

## MODIFIED

### FR-002

Old:

> WHEN the response is received THE SYSTEM SHALL set `status`, `href` (final URL), `etag`,
> `modified`, `headers`, and replace `encoding` with the header charset when present.

New:

> WHEN the response is received THE SYSTEM SHALL set `status`, `href` (final URL), `etag`,
> `modified` and `headers`, and decode the body with the `Content-Type` charset taking part
> ([[text-processing/spec]] FR-001, FR-002). `encoding` names the encoding actually used and is
> never overwritten with the header label; a 304 result reports `utf-8`.

### FR-006

Old:

> hour. The user agent is capped at 512, `etag` at 1024 and `modified` at 64.

New:

> hour. The user agent is capped at 512 characters, `etag` at 1024 bytes and `modified` at 64
> bytes; `etag` and `modified` are cut back to a character boundary.

### Data Model

Old:

> `FeedHttpClient`, `FeedHttpResponse { status, url, headers, body, etag, last_modified,
> content_type, encoding }`.

New:

> `FeedHttpClient`, `FeedHttpResponse { status, url, headers, body, etag, last_modified,
> content_type }`. `content_type` is the single source of the header charset.

### Edge Cases

Old:

> | Long non-ASCII `etag` or `modified` | Can panic (#540) |

New:

> | Long non-ASCII `etag` or `modified` | Truncated at a character boundary, no panic |
> | `charset` on a JSON body, or an unknown or `replacement` label | Ignored |

### Known Discrepancies

Old:

> - Header charset is reported but not used for decoding (#541).

New:

> - The response body is unbounded (#553).
> - The `parse_url` example lacks `required-features`, so builds without `http` fail (#569).

## REMOVED

**FeedHttpResponse::encoding, FeedHttpResponse::extract_charset_from_content_type**

Public field and method (breaking). Use `util::encoding::extract_charset_from_content_type`.

## Deviations

None.
