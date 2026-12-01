---
aliases:
  - Project Principles
tags:
  - sdd
  - constitution
created: 2026-12-01
status: permanent
related:
  - "[[MOC-specs]]"
---

# Project Constitution

> [!important]
> Rules governing all development in `feedparser-rs`. Specifications, plans and tasks must
> comply with them.

## Purpose

A tolerant RSS, Atom and JSON Feed parser written in Rust, with Python and Node.js bindings,
following the behaviour of Python `feedparser` (field names, version strings, `bozo` flag).

## I. Architecture

Cargo workspace, resolver 2.

| Crate | Directory | Role |
|-------|-----------|------|
| `feedparser-rs` | `crates/feedparser-rs-core` | Parser, types, utilities, HTTP fetcher (feature `http`, on by default) |
| `feedparser-rs-node` | `crates/feedparser-rs-node` | napi-rs bindings, published to npm as `feedparser-rs` |
| `feedparser-rs-py` | `crates/feedparser-rs-py` | PyO3 bindings, published to PyPI as `feedparser-rs` |

All parsing logic lives in the core crate; bindings only convert options and results.

## II. Technology Stack

- Rust edition 2024, MSRV 1.91.0, workspace version 0.7.2.
- XML: `quick-xml`; JSON: `serde_json`; encodings: `encoding_rs`; dates: `jiff`;
  sanitization: `ammonia`; HTTP: `reqwest` (blocking, `rustls`).
- Dependency versions are declared only in the root `[workspace.dependencies]`.
- Supply chain: `deny.toml` (`cargo deny check`).

## III. Tolerant Parsing (non-negotiable)

- Malformed input never panics or aborts the process; extract what is possible and set
  `bozo = true` with `bozo_exception`.
- `Err` is reserved for conditions outside tolerant parsing (size limit, HTTP failure).
  Current exceptions are listed in [[core-parsing/spec]].
- Every collection and text field fed by input is bounded by `ParserLimits`.
  Known gaps: #553, #554.
- Dates are parsed only by `util/date.rs::parse_date`.

## IV. Code Style and Lints

- `clippy::all`, `pedantic`, `nursery` as warnings; `unwrap_used`, `expect_used`, `panic` denied.
- `unsafe_code` warned; avoid it.
- `#![forbid(clippy::too_many_arguments)]` in the core crate.
- Parser functions target under 50 lines, hard limit 100.
- Public items carry doc comments.
- `feedparser-rs-py` is excluded from workspace clippy and nextest runs and does not inherit
  workspace lints (#543).

## V. Testing

```bash
cargo +nightly fmt --all -- --check
cargo clippy --all-targets --all-features --workspace --exclude feedparser-rs-py -- -D warnings
cargo nextest run --all-features --workspace --exclude feedparser-rs-py
RUSTFLAGS="-D warnings" RUSTDOCFLAGS="--deny rustdoc::broken_intra_doc_links" cargo doc --no-deps --workspace --exclude feedparser-rs-py
```

CI (`.github/workflows/ci.yml`) additionally runs `cargo deny`, doctests, Python tests,
Node.js tests, generated-binding drift check, coverage and an MSRV check. Rust tests run on
Linux, macOS and Windows.

## VI. Security

- Feed content is untrusted: HTML sanitization is on by default; URL fetching is SSRF-checked.
- No secrets in the repository.

## VII. Compatibility

Pre-1.0: breaking changes are allowed and must be recorded in `CHANGELOG.md`.

## VIII. Process

- Branch naming per `.claude/rules/branching.md`.
- `CHANGELOG.md` is updated in every PR.
- Specifications live only in `specs/`, are edited by the `sdd` agent and are updated in the
  same PR as the functionality they describe ([[MOC-specs]]).

## Unknowns

- [NEEDS CLARIFICATION: no performance targets are defined; `README.md` states a speed ratio
  against Python feedparser that no test enforces.]
- [NEEDS CLARIFICATION: the intended level of API parity with Python `feedparser` is not
  enumerated anywhere; specs describe only implemented behaviour.]
