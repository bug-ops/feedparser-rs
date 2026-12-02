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

Promise-based or off-thread `parse` and `parseWithOptions` (they run synchronously); browser or WASM builds.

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

WHEN `ParseOptions` is given THE SYSTEM SHALL honour `limits` (every `ParserLimits` field in
camelCase, for example `maxFeedSizeBytes` default 100 MiB, `maxEntries`, `maxTextLength`),
`sanitizeHtml` (default true) and `resolveRelativeUris` (default true); an omitted limit uses the
core default. A limit must be an integer between 0 and 2^53-1 that fits `usize`; otherwise the
call throws (a rejected Promise for `parseUrl*`) with status `InvalidArg` naming
`limits.<field>`. `maxSize` is removed: setting it throws `InvalidArg` ("maxSize was removed; use
limits.maxFeedSizeBytes") instead of silently dropping a size cap (#633).

**Priority**: must

### FR-004

WHEN input is larger than `limits.maxFeedSizeBytes` THE SYSTEM SHALL throw before copying it. In
`parseUrlWithOptions`, the same limit bounds the download ([[http-fetching/spec]] FR-007).

**Priority**: must

### FR-005

WHEN dates are returned THE SYSTEM SHALL expose the raw or formatted string and a `*Parsed`
number of milliseconds since the epoch.

**Priority**: must

### FR-006

WHEN the core errors THE SYSTEM SHALL throw with status `InvalidArg` for XML, format and encoding errors and `GenericFailure` for I/O, fetch and unknown errors. A fetch failure
rejects the `parseUrl*` Promise with an `Error` whose `name` is `FetchError` and whose `code` names
the variant: `ERR_HTTP_STATUS` (`status`, `url`), `ERR_BLOCKED_ADDRESS`, `ERR_TOO_MANY_REDIRECTS`,
`ERR_BODY_TOO_LARGE` (`limit`), `ERR_INVALID_HEADER`, `ERR_INVALID_URL`, `ERR_TRANSPORT`
(`isTimeout`) and `ERR_FETCH` for variants added later ([[http-fetching/spec]] FR-008, #634).

**Priority**: must

### FR-007

WHEN `json_extensions` values are exposed, on feed, entry and (as `jsonExtensions`) `Person`, `Link`
and `Enclosure` (#659), THE SYSTEM SHALL drop nested `__proto__`,
`constructor` and `prototype` keys and return unsigned integers above `u32::MAX` as strings.

**Priority**: must

### FR-008

WHEN `parseUrl` or `parseUrlWithOptions` is called THE SYSTEM SHALL return a `Promise<ParsedFeed>`
and run the request on the libuv thread pool (default size 4) instead of blocking the event loop;
conversion to JavaScript objects runs back on the JS thread (#636).

**Priority**: must

### FR-009

WHEN an entry has an image ([[podcast/spec]] FR-013, [[json-feed/spec]] FR-003) THE SYSTEM SHALL
expose it as `Entry.image` (#635).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-POR-001

Prebuilt targets: macOS x64 and arm64, Linux gnu x64 and arm64, Windows x64. The npm package is
one package that ships all five binaries (`feedparser-rs.darwin-x64.node`, `darwin-arm64`,
`linux-x64-gnu`, `linux-arm64-gnu`, `win32-x64-msvc`), listed by name in `package.json` `files`;
there are no per-platform packages or `optionalDependencies` and no `prepublishOnly` step (#628).
The `npm-publish` release job asserts exactly these five binaries, packs with `npm pack
--ignore-scripts`, asserts five `.node` entries in the tarball, installs the tarball in a clean
directory and loads it (`parse` returns the expected title; this runs on ubuntu x64, so only
linux-x64-gnu is exercised), then publishes that same tarball with provenance. Release steps run
with `shell: bash` (`pipefail`), so a failed `npm publish` fails the job; only the "already
published" message is tolerated (#629).

The Linux gnu binaries target glibc 2.17: they are built with `--use-napi-cross` using the
`@napi-rs/cross-toolchain` 1.0.5 packages, installed from an sha512-pinned tarball, and a release
gate fails when the highest `GLIBC_` symbol of a binary exceeds 2.17 or no such symbol is found.
Measured maxima: aarch64 2.17, x86_64 2.16 (#648).

### NFR-MNT-001

Committed `index.js` and `index.d.ts` match the generated output (checked in CI).

## 5. Data Model

`#[napi(object)]` mirrors of the core types in `src/lib.rs`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| URL string passed to `parse` | Treated as feed content |
| `string` content whose XML declaration names another encoding | The label is ignored; `encoding` is `utf-8` |
| `limits.maxFeedSizeBytes` with `parseUrlWithOptions` | The download fails once the body exceeds it |
| `maxSize` in `ParseOptions` | Throws `InvalidArg` |
| `limits` field negative, fractional, non-finite or above 2^53-1 | Throws `InvalidArg` naming the field |
| `parseUrl*` on a blocked address or 4xx/5xx | Promise rejects with `name='FetchError'` and a `code` |
| Parsing large input | Synchronous; blocks the event loop |

## 7. Success Criteria

`node --test` suites in `__test__/` (including `str-input.spec.mjs`, `limits.spec.mjs`, `parse-url-async.spec.mjs` and `entry-image.spec.mjs`) pass in CI; the crate's Rust unit tests also run in the
Ubuntu, Node.js 22 leg of `test-node`, including on Node-only pull requests.

## 8. Agent Boundaries

### Always
- Regenerate `index.js` and `index.d.ts` after changing the binding or the version.

### Ask First
- Changing exported names or types.

### Never
- Hand-edit generated files.

## 9. Known Discrepancies and Open Items

- Other-platform binaries load only on their own runners; the release smoke test covers linux-x64-gnu.
- [NEEDS CLARIFICATION: the exact field set of each interface is not enumerated here;
  `index.d.ts` is authoritative.]

## See Also

- [[MOC-specs]]
