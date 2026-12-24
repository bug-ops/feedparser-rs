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

WHEN the status is 400 or above `parse_url*` SHALL return
`Err(FeedError::Fetch(FetchError::Status { status, url }))` ("HTTP {status} for URL: {url}"), also
when the body is over the size limit. `FeedHttpClient::get` still returns `Ok` for any status.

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
hour. The user agent is capped at 512 bytes (cut back to a character boundary, #645), `etag` at 1024 bytes and `modified` at 64
bytes; `etag` and `modified` are cut back to a character boundary.

**Priority**: should

### FR-007

WHEN a response body is read THE SYSTEM SHALL read at most one byte more than the limit, counted on
decompressed bytes. For a status below 400 a longer body returns
`Err(FeedError::Fetch(FetchError::BodyTooLarge { limit }))` "Response body exceeds the limit of {limit} bytes"; for 400 and above the body
is truncated to the limit so that the status survives. A body of exactly the limit is accepted.
`parse_url*` use `limits.max_feed_size_bytes`; `FeedHttpClient` defaults to
`ParserLimits::default().max_feed_size_bytes` (100 MiB) and `with_max_body_size` changes it
(`usize::MAX` removes the bound).

**Priority**: must

### FR-008

WHEN a fetch fails THE SYSTEM SHALL report a typed `FetchError` (`http::FetchError`, wrapped as
`FeedError::Fetch`, which replaces `FeedError::Http`; `FeedError`'s Display is "HTTP error: {0}"):

| Variant | Meaning |
|---------|---------|
| `Status { status: HttpStatus, url }` | Status of 400 or above (`HttpStatus` holds only such codes; `as_u16()`) |
| `BlockedAddress { reason: SsrfRejection }` | URL, redirect hop or resolved address rejected ([[safety/spec]] FR-008) |
| `TooManyRedirects` | More than `MAX_REDIRECTS` hops |
| `BodyTooLarge { limit }` | FR-007 |
| `InvalidHeader { name: HeaderField }` | A request header value was invalid |
| `InvalidUrl(UrlParseError)` | The URL did not parse |
| `Transport(TransportError)` | Anything else; `is_timeout()`, source chain kept |

The redirect policy and the DNS resolver attach a typed `FetchError` to the `reqwest` error chain
and `FetchError::from_request_error` returns the first one found, otherwise `Transport`.
`FetchError`, `TransportError` and the opaque `UrlParseError` (crate root, `http` feature) are `Clone` and `FetchError` is
`#[non_exhaustive]`. `http::validate_url` returns `Result<Url, FetchError>`. Display texts keep
their earlier wording, except that the cloud-metadata rule reads "AWS metadata endpoint not
allowed" and `BlockedAddress` shows only the SSRF text. Both bindings map the variants
([[python-bindings/spec]] FR-006, [[node-bindings/spec]] FR-006) (#634). The public helper `feedparser_rs::http::error_chain(&dyn Error)` joins an error and its `source()` chain with ": "; both bindings use it to build the message of a fetch error.

**Priority**: must

### FR-009

WHEN `parse_url*` receives a feed THE SYSTEM SHALL give the parser a document base for relative links
([[text-processing/spec]] FR-005): `Content-Location` resolved against the final URL when the result
is a safe http(s) URL, else the final URL when safe, else none. A base over 512 bytes is retried
without its query and fragment, else not used; an unusable or over-long `Content-Location` falls back
to the final URL (#760).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-SEC-001

TLS uses `rustls` (0.23.48 or newer in the lock file) with `aws-lc-rs`, which offers the hybrid
`X25519MLKEM768` key exchange first (#681). Classical peers and Web PKI signatures remain a recorded
post-quantum risk (#692).

### NFR-SEC-002

The downloaded body is bounded (FR-007).

## 5. Data Model

`FeedHttpClient`, `FeedHttpResponse { status, url, headers, body, etag, last_modified,
content_type }` (`#[non_exhaustive]`, built with `FeedHttpResponse::new(status, url)`), `FetchError`, `HttpStatus`, `HeaderField`,
`TransportError`. `content_type` is the single source of the header charset.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Non-UTF-8 header values | Dropped from `headers` |
| Repeated header names | Last value kept |
| Long non-ASCII `etag` or `modified` | Truncated at a character boundary, no panic |
| `charset` on a JSON body, or an unknown or `replacement` label | Ignored |
| Small compressed response expanding past the limit | Rejected per FR-007 |
| 4xx or 5xx through `get` | `Ok` with the status; only `parse_url*` raises `Status` |
| Limit of 0 | Any non-empty body is over the limit |

## 7. Success Criteria

`http_integration.rs`, `test_634_fetch_errors.rs` and unit tests pass.

## 8. Agent Boundaries

### Always
- Route every request through SSRF validation.

### Ask First
- Adding proxy support, async API or new dependencies.

### Never
- Introduce `openssl`.

## 9. Known Discrepancies and Open Items

- `FeedHttpClient::get` extra headers can override the standard ones; callers own that choice.
- Python `parse_url` takes no limits (use `parse_url_with_limits`).

## See Also

- [[MOC-specs]]
