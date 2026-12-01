---
aliases:
  - HTTP Fetching
tags:
  - sdd
  - spec
  - http
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[safety/spec]]"
---

# Feature: HTTP Fetching

## 1. Overview

Fetch a feed over HTTP(S) and parse it, with conditional GET and SSRF protection. Cargo feature
`http`, enabled by default.

### Out of Scope

Authentication helpers, proxies (explicitly disabled), async API, caching, retries.

## 2. User Stories

### US-001: Polite polling

AS A poller I WANT ETag and Last-Modified support SO THAT unchanged feeds are not downloaded.

```
GIVEN the etag from a previous fetch
WHEN parse_url is called and the server answers 304
THEN status is 304, entries are empty and the supplied etag and modified are returned
```

## 3. Functional Requirements

### FR-001

WHEN `parse_url*` is called THE SYSTEM SHALL validate the URL ([[safety/spec]] FR-008), send
`User-Agent`, `Accept`, `Accept-Encoding: gzip, deflate, br` and, if given, `If-None-Match` and
`If-Modified-Since`, then parse the body with the given options.

**Priority**: must

### FR-002

WHEN the response is received THE SYSTEM SHALL set `status`, `href` (final URL), `etag`,
`modified` and `headers`, and decode the body with the `Content-Type` charset taking part
([[text-processing/spec]] FR-001, FR-002). `encoding` names the encoding actually used and is
never overwritten with the header label; a 304 result reports `utf-8`.

**Priority**: must

### FR-003

WHEN the status is 400 or above THE SYSTEM SHALL return `Err(FeedError::Http)`.

**Priority**: must

### FR-004

WHEN redirected THE SYSTEM SHALL validate every hop and fail beyond the redirect cap
(`MAX_REDIRECTS = 10`).

**Priority**: must

### FR-005

WHEN resolving a host name THE SYSTEM SHALL discard non-public addresses and fail if none
remain.

**Priority**: must

### FR-006

WHEN no timeout is configured THE SYSTEM SHALL use 30 seconds; `with_timeout` is capped at one
hour. The user agent is capped at 512 characters, `etag` at 1024 bytes and `modified` at 64
bytes; `etag` and `modified` are cut back to a character boundary.

**Priority**: should

## 4. Non-Functional Requirements

### NFR-SEC-001

TLS uses `rustls`.

### NFR-SEC-002

The downloaded body shall be bounded. Not met today (#553).

## 5. Data Model

`FeedHttpClient`, `FeedHttpResponse { status, url, headers, body, etag, last_modified,
content_type }`. `content_type` is the single source of the header charset.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Non-UTF-8 header values | Dropped from `headers` |
| Repeated header names | Last value kept |
| Long non-ASCII `etag` or `modified` | Truncated at a character boundary, no panic |
| `charset` on a JSON body, or an unknown or `replacement` label | Ignored |

## 7. Success Criteria

`http_integration.rs` and unit tests pass.

## 8. Agent Boundaries

### Always
- Route every request through SSRF validation.

### Ask First
- Adding proxy support, async API or new dependencies.

### Never
- Introduce `openssl`.

## 9. Known Discrepancies and Open Items

- The response body is unbounded (#553).
- The `parse_url` example lacks `required-features`, so builds without `http` fail (#569).
- `FeedHttpClient::get` extra headers can override the standard ones; callers own that choice.
- Python `parse_url` takes no limits (use `parse_url_with_limits`).

## See Also

- [[MOC-specs]]
