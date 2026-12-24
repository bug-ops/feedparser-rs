---
aliases:
  - CLI Plan
tags:
  - sdd
  - plan
  - cli
created: 2026-12-23
status: permanent
related:
  - "[[cli/spec]]"
  - "[[constitution]]"
---

# Technical Plan: Command Line Tool and Agent Skill

> [!info] References
> **Spec**: [[cli/spec]]

## 1. Architecture

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Shape | Binary-only crate, no library target | No second public API before 1.0.0 |
| Core access | Public API of `feedparser-rs` with default features; no core change | The `serde` feature is not needed: the CLI has its own output types |
| Arguments | `clap` 4 with derive, `try_parse` so errors become JSON | Ranges and help without hand parsing |
| Errors | One `CliError` enum; code and exit status derived from it by exhaustive match | No stringly typed codes |
| Dates | `Display` of the core `Timestamp` | No direct `jiff` dependency |
| Id hash | FNV-1a 64 in the crate | `DefaultHasher` may change between Rust releases; no dependency |
| Block breaks | Parse unsanitized, rename dropped block tags to `div`, `sanitize_feed`; separators in a pre-pass before `strip_tags` | Sanitizing still sees every value; core behaviour unchanged (#784) |

```mermaid
graph LR
    A[args] --> B[load: URL, path, stdin]
    B --> C[feedparser-rs]
    C --> D[select, id, text, caps]
    D --> E[bounded JSON on stdout]
```

## 2. Project Structure

```
crates/feedparser-rs-cli/
  Cargo.toml        # [[bin]] name = "fprs", lints inherited
  README.md
  src/main.rs       # arguments, exit code, the one write to stdout
  src/source.rs     # Source, bounded reading, loading
  src/id.rs         # EntryId
  src/text.rs       # plain text, control removal, caps
  src/output.rs     # documents, byte bound
  src/error.rs      # CliError, mapping from FeedError and FetchError
  tests/            # acceptance_cli{,_holdout}.rs run the binary through CARGO_BIN_EXE_fprs
skills/reading-feeds/SKILL.md
```

Root `Cargo.toml`: add the member, `clap`, and `feedparser-rs = { path =
"crates/feedparser-rs-core", version = "<workspace version>" }` in `[workspace.dependencies]`; the
release process bumps that version too.

## 3. CI, Release and Tooling

| Place | Change |
|-------|--------|
| `.github/workflows/ci.yml`, `changes` filter `rust-core` | Add `crates/feedparser-rs-cli/**`; without it Rust tests skip CLI-only pull requests |
| `.config/mise/config.toml` | None: `lint:*`, `test:*`, `coverage:rust`, `msrv` and `deny` already run over the workspace. There is no root `mise.toml` and no Makefile |
| `semver` job | None: it checks `feedparser-rs` only, and a binary has no library API |
| `.github/workflows/release.yml` | Verify and publish the CLI after the core; later, archive jobs feeding `github-release` |
| `codecov.yml`, `.github/labeler.yml` | CLI path in the `rust-core` flag; component label |
| `deny.toml` | No change expected; confirm with `cargo deny check` and `cargo tree -i ring` |
| `specs/constitution.md`, `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md` | Fourth crate, installation, entry |

`.cargo/config.toml` denies warnings, so the crate must build warning-free.

## 4. Testing Strategy

SSRF protection rejects loopback, so the binary cannot be tested against a local mock server.

| Level | Covers |
|-------|--------|
| Unit | Mapping of constructed results (304, `ParsedFeed::new()` variants) and of each `FetchError` variant to documents and exit codes; ids; text conversion; caps and the byte bound |
| Integration (`tests/acceptance_cli*.rs`) | File and stdin paths, usage errors, `blocked_address` with no network, one document on stdout, `fetch` to `show` round trip over fixtures, closed pipe |
| Manual | Live feeds of #759: size, ids, conditional GET |

No new dev-dependency: `std::process::Command` is enough.

## 5. Contracts

The only public surface is the command line; there are no new public Rust items.

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `fprs fetch` | One source; validators only with a URL | One document of at most 65536 bytes, exit 0 to 3 per FR-012 | Order of stderr relative to stdout |
| `fprs show` | An id from the same release of `fprs` | The matching entry, or `entry_not_found` | Ids from another release |
| `--help`, `--version` | none | Plain text, exit 0 | Exact wording |

## 6. Security

The threats are injected prose (skill guidance only), shell injection through feed-controlled
values (FR-007, FR-013), context flooding (FR-009), SSRF (library policy) and exfiltration through
an unprompted fetch (FR-014). Titles and links stay attacker-controlled text.

## 7. Performance

One parse per run, no async runtime of its own. Ids cost one linear pass over the entries. The
byte bound is enforced by serializing again after dropping an entry, at most 100 times.

## 8. Rollout

1. Crate, tests, skill and CI filter; not released.
2. Publication with the next workspace release (`cargo install`).
3. Prebuilt archives once the contract is stable.

## 9. Constitution Compliance

Tolerant parsing, limits, date parsing and URL safety stay in the core. Lints, MSRV, unsafe ban
and English documentation apply (NFR-CMP-001).

## 10. Risks / Open Questions

| Risk | Mitigation |
|------|------------|
| Output contract churn | Pre-1.0, record in `CHANGELOG.md` |
| Relative links are less useful to an agent | Resolved: fetched feeds have a document base (#760); files and stdin do not |
| Deeply nested HTML is escaped by the sanitizer and then decoded, so tags appear in `text` | Accepted: it is data, bounded by `--max-chars` |
| First crates.io publication | By hand with a token ([[cli/spec]] FR-015) |
| Archive targets | [NEEDS CLARIFICATION: target list] |
| Skill distribution | Repository file only for now; other channels open |

## See Also

- [[MOC-specs]]
