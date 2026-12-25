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

Cargo workspace, resolver 3. `fuzz/` is a standalone crate excluded from it.

| Crate | Directory | Role |
|-------|-----------|------|
| `feedparser-rs` | `crates/feedparser-rs-core` | Parser, types, utilities, HTTP fetcher (feature `http`, on by default) |
| `feedparser-rs-node` | `crates/feedparser-rs-node` | napi-rs bindings, published to npm as `feedparser-rs` |
| `feedparser-rs-py` | `crates/feedparser-rs-py` | PyO3 bindings, published to PyPI as `feedparser-rs` |
| `feedparser-rs-cli` | `crates/feedparser-rs-cli` | `fprs` command line tool, published to crates.io ([[cli/spec]]) |
| `feedparser-rs-formal-tests` | `crates/feedparser-rs-formal-tests` | Differential tests against the Lean oracle, not published |

All parsing logic lives in the core crate; bindings and the CLI only convert options and results.

`formal/` holds the Lean 4 model and proofs of the SSRF rules ([[safety/spec]] FR-019 to FR-021).

## II. Technology Stack

- Rust edition 2024, MSRV 1.100.0, workspace version 0.9.1.
- XML: `quick-xml`; JSON: `serde_json`; encodings: `encoding_rs`; dates: `jiff`;
  sanitization: `ammonia`; HTTP: `reqwest` (blocking, `rustls`).
- Dependency versions are declared only in the root `[workspace.dependencies]`.
- Supply chain: `deny.toml` (`cargo deny check`); it bans `ring` and a second `html5ever` version.

## III. Tolerant Parsing (non-negotiable)

- Malformed input never panics or aborts the process; extract what is possible and set
  `bozo = true` with `bozo_exception`.
- `Err` is reserved for conditions outside tolerant parsing (size limit, HTTP failure).
  Current exceptions are listed in [[core-parsing/spec]].
- Every collection and text field fed by input is bounded by `ParserLimits`.
- Dates are parsed only by `util/date.rs::parse_date`.

## IV. Code Style and Lints

- `clippy::all`, `pedantic`, `nursery` as warnings; `unwrap_used`, `expect_used`, `panic`,
  `string_slice`, `unreachable` denied. `clippy.toml` allows unwrap, expect and panic in tests.
- `unsafe_code` denied workspace-wide and forbidden (`#![forbid(unsafe_code)]`) in `feedparser-rs` and `feedparser-rs-py`; the node crate cannot forbid it because `#[napi]` emits `allow(unsafe_code)`. An unavoidable use needs a scoped `#[expect(unsafe_code, reason = "..")]` outside the forbidden crates (#571).
- Suppressions are `#[expect(lint, reason = "..")]`; `clippy::allow_attributes` is denied
  workspace-wide and `allow_attributes_without_reason` is on (#712).
- `.cargo/config.toml` denies warnings in every Cargo build; the release and fuzz workflows set
  `CARGO_BUILD_WARNINGS=warn`.
- `#![forbid(clippy::too_many_arguments)]` in the core crate.
- Parser functions target under 50 lines, hard limit 100.
- Public items carry doc comments.
- All three crates inherit the workspace lints and are covered by workspace clippy (needs a
  Python interpreter). `feedparser-rs-py` stays excluded from workspace test, doc and coverage
  commands.

## V. Testing

```bash
cargo +nightly fmt --all -- --check
cargo clippy --all-targets --all-features --workspace -- -D warnings
cargo nextest run --all-features --workspace --exclude feedparser-rs-py
RUSTFLAGS="-D warnings" RUSTDOCFLAGS="--deny rustdoc::broken_intra_doc_links" cargo doc --no-deps --workspace --exclude feedparser-rs-py
```

CI (`.github/workflows/ci.yml`) additionally runs `cargo deny`, doctests, Python tests,
Node.js tests, generated-binding drift check, coverage, an MSRV check and, on pull requests,
a `semver` job and a `gitleaks` secret scan of the full history (required check, configured by
`.gitleaks.toml`, #666). Python is tested on 3.11 to 3.15, and on free-threaded
3.14t and 3.15t on Linux. Parser invariants have property tests
(#576). Rust tests run on
Linux, macOS and Windows. Fuzzing runs in a separate, non-required workflow ([[safety/spec]]).

The `semver` job runs `cargo semver-checks check-release -p feedparser-rs` against the pull
request's base commit. The release type is `minor` without the `breaking-change` label (API may be
added, not broken) and `major` with it (cargo-semver-checks calls a breaking release major even
before 1.0.0). `ci.yml` also reacts to `unlabeled` events and `semver` is part of `ci-success`
(#637). The `breaking-change` label must exist in the repository.

Workflows pin every action to a full commit SHA with a version comment. The jobs of `ci.yml` and
the Copilot setup workflow save Rust caches only on `main`.

The coding agent setup is `.github/workflows/copilot-setup-steps.yml` with a job named
`copilot-setup-steps` (`contents: read`, 45 minute timeout). It runs on manual dispatch, and on
pushes to `main` and pull requests that change that file. `release.yml` restores no dependency or
build caches. Dependabot waits 7 days before version updates in every ecosystem.

`release.yml` grants `contents: read` at the top level. Only the jobs that publish with trusted
publishing get `id-token: write` (crates.io, PyPI, npm) and only the GitHub release job gets
`contents: write`. The npm publish job installs an exact npm version (11.21.3; trusted publishing
needs 11.5.1 or later), which Dependabot does not track. The job asserts the five native
binaries, packs and installs the tarball in a clean directory, loads it, and publishes that same
tarball; run steps use `shell: bash` so `pipefail` applies ([[node-bindings/spec]] NFR-POR-001,
#628, #629).

Every workflow checkout sets `persist-credentials: false`, and the npm publish job installs no
dependencies while it holds the OIDC grant (#625, #626).

Copilot setup steps run clippy over the whole workspace and save the cargo cache only on `main`
(#567, #613).

A change to the classifier, the resolver filter or `formal/` passes the proof gate and the
differential tests; the statements and the model are approved by a maintainer
([[ci-tooling/spec]] FR-010).

## VI. Security

- Feed content is untrusted: HTML sanitization of markup is on by default (`text/plain` values are
  returned unescaped, [[safety/spec]] FR-016), URL fields carry only acceptable schemes and URL
  fetching is SSRF-checked.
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
