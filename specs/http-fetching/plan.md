---
aliases:
  - HTTP Fetching Plan
tags:
  - sdd
  - plan
  - http
created: 2026-12-01
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Technical Plan: HTTP Fetching

## 1. Architecture

`http/client.rs` (blocking `reqwest`, custom redirect policy), `http/resolver.rs`
(`SsrfSafeResolver`, blocking lookup on a Tokio task), `http/response.rs`,
`http/validation.rs`; `parse_url*` live in `lib.rs`.

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse_url(url, etag, modified, agent)` | none | Default options; `Err(FeedError::Fetch)` on invalid URL, blocked address, network error or status >= 400 | none |
| `parse_url_with_limits(.., limits)` | none | Default options with limits | none |
| `parse_url_with_options(.., options)` | none | FR-001 to FR-003; the response `content_type` takes part in decoding | none |
| `FeedHttpClient::new()` | none | Client or `Err` | none |
| `FeedHttpClient::get(url, etag, modified, extra)` | none | `FeedHttpResponse` for any status; empty body on 304; body limit per spec FR-007 | none |
| `FeedHttpClient::with_max_body_size(max_bytes)` | none | Sets the body limit used by `get` | none |
| `http::validate_url(url)` | none | Parsed `Url` or `Err(FetchError)` | none |
| `FetchError::from_request_error(err)` | `reqwest` failure | First typed `FetchError` in the source chain, else `Transport` | none |

## 3. Testing Strategy

`mockito` based unit tests, `crates/feedparser-rs-core/tests/http_integration.rs`.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| A caller raises the body limit | Larger downloads | Default matches the parser limit |
