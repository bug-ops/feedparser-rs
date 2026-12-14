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
| `parse(source)` | `Buffer` or `string` | `ParsedFeed`; throws per FR-004, FR-006; a `string` goes to `parse_str_with_options` | none |
| `parseWithOptions(source, options?)` | same | Same with options | none |
| `parseUrl(url, etag?, modified?, userAgent?)` | `string` | Fetch and parse | none |
| `parseUrlWithOptions(.., options?)` | same | Same with options | none |
| `detectFormat(source)` | `Buffer` or `string` | Version string | none |

## 3. Testing Strategy

`mise run test:node`; `cargo nextest run -p feedparser-rs-node --lib --all-features`;
`mise run check:node-generated` for drift.

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Rust unit tests run in one CI matrix leg only on Node-only PRs | Platform-specific regressions slip until `main` | `test-rust` on push |
