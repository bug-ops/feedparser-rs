---
aliases:
  - Safety Plan
tags:
  - sdd
  - plan
  - security
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Technical Plan: Sanitization, Limits, URL Safety

## 1. Architecture

- `options.rs`, `limits.rs`: configuration.
- `util/sanitize.rs`: `ammonia` builder and `sanitize_feed`, run once after parsing.
- `util/ssrf.rs`: URL, IP and domain rules, shared by `util/base_url.rs`, `http/validation.rs`
  and `http/resolver.rs`.

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Nesting guard | Linear pre-scan mirroring HTML auto-closing | Avoid expensive tree building on hostile markup |

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `util::sanitize::sanitize_html(s)` | none | Allow-listed HTML (no nesting guard) | none |
| `util::sanitize::sanitize_feed(feed, limits)` | none | FR-001 fields sanitized in place | Calling twice is not specified |
| `decode_entities`, `strip_tags` | none | Entities decoded; all tags removed | none |
| `util::is_safe_url(url)` | none | `true` only if SSRF validation passes; no DNS lookup | none |
| `ParserLimits::check_*` | none | `Err(LimitError)` past the limit (`check_collection_size` errs when already at it) | none |

## 3. Testing Strategy

The integration files listed in [[safety/spec]] plus unit tests in the three modules.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| New field forgotten in `sanitize_feed` | Script injection | Boundary rule in the spec |
| New IANA ranges | SSRF gap | Periodic review |
