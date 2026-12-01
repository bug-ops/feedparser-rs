---
aliases:
  - Node.js Bindings Plan
tags:
  - sdd
  - plan
  - node
created: 2026-12-01
status: permanent
related:
  - "[[node-bindings/spec]]"
---

# Technical Plan: Node.js Bindings

## 1. Architecture

napi-rs `cdylib` (`src/lib.rs`, `src/error.rs`, `build.rs`); pnpm; Biome for lint.

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse(source)` | `Buffer` or `string` | `ParsedFeed`; throws per FR-004, FR-006 | none |
| `parseWithOptions(source, options?)` | same | Same with options | none |
| `parseUrl(url, etag?, modified?, userAgent?)` | `string` | Fetch and parse | none |
| `parseUrlWithOptions(.., options?)` | same | Same with options | none |
| `detectFormat(source)` | `Buffer` or `string` | Version string | none |

## 3. Testing Strategy

`cargo make test-node`; `test-node-verify-generated` for drift.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Rust unit tests skipped on node-only PRs | Regressions slip | #546 |
