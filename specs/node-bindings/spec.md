---
aliases:
  - Node.js Bindings
tags:
  - sdd
  - spec
  - node
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: Node.js Bindings

## 1. Overview

The npm package `feedparser-rs` (Node.js 18 or newer) exposes the parser through napi-rs.

### Out of Scope

Promise-based or off-thread parsing; browser or WASM builds.

## 2. User Stories

### US-001: Typed parsing from Node.js

AS A Node.js developer I WANT typed results SO THAT I can use feeds from TypeScript.

## 3. Functional Requirements

### FR-001

WHEN the package is loaded THE SYSTEM SHALL export `parse`, `parseWithOptions`, `parseUrl`,
`parseUrlWithOptions`, `detectFormat` and the TypeScript interfaces in `index.d.ts`.

**Priority**: must

### FR-002

WHEN `parse*` receives a `Buffer` or `string` THE SYSTEM SHALL parse it as content; URLs are
fetched only by `parseUrl*`. A `string` is parsed as already decoded text
([[core-parsing/spec]] FR-016).

**Priority**: must

### FR-003

WHEN `ParseOptions` is given THE SYSTEM SHALL honour `maxSize` (default 100 MiB),
`sanitizeHtml` (default true) and `resolveRelativeUris` (default true); other limits use core
defaults.

**Priority**: must

### FR-004

WHEN input is larger than `maxSize` THE SYSTEM SHALL throw before copying it. In
`parseUrlWithOptions`, `maxSize` bounds the download ([[http-fetching/spec]] FR-007).

**Priority**: must

### FR-005

WHEN dates are returned THE SYSTEM SHALL expose the raw or formatted string and a `*Parsed`
number of milliseconds since the epoch.

**Priority**: must

### FR-006

WHEN the core errors THE SYSTEM SHALL throw with status `InvalidArg` for XML, format, encoding,
JSON and URL errors and `GenericFailure` for I/O, HTTP and unknown errors.

**Priority**: must

### FR-007

WHEN `json_extensions` values are exposed THE SYSTEM SHALL drop nested `__proto__`,
`constructor` and `prototype` keys and return unsigned integers above `u32::MAX` as strings.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-POR-001

Prebuilt targets: macOS x64 and arm64, Linux gnu x64 and arm64, Windows x64.

### NFR-MNT-001

Committed `index.js` and `index.d.ts` match the generated output (checked in CI).

## 5. Data Model

`#[napi(object)]` mirrors of the core types in `src/lib.rs`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| URL string passed to `parse` | Treated as feed content |
| `string` content whose XML declaration names another encoding | The label is ignored; `encoding` is `utf-8` |
| `maxSize` with `parseUrlWithOptions` | The download fails once the body exceeds it |
| Parsing large input | Synchronous; blocks the event loop |

## 7. Success Criteria

`node --test` suites in `__test__/` (including `str-input.spec.mjs`) pass in CI; the crate's Rust unit tests also run in the
Ubuntu, Node.js 22 leg of `test-node`, including on Node-only pull requests.

## 8. Agent Boundaries

### Always
- Regenerate `index.js` and `index.d.ts` after changing the binding or the version.

### Ask First
- Changing exported names or types.

### Never
- Hand-edit generated files.

## 9. Known Discrepancies and Open Items

- Only `maxSize` is configurable among limits.
- The crate does not compile with `--no-default-features` (#568).
- [NEEDS CLARIFICATION: the exact field set of each interface is not enumerated here;
  `index.d.ts` is authoritative.]

## See Also

- [[MOC-specs]]
