---
aliases:
  - CI Tooling Plan
tags:
  - sdd
  - plan
  - ci
created: 2026-12-14
status: permanent
related:
  - "[[ci-tooling/spec]]"
  - "[[constitution]]"
---

# Technical Plan: CI and Developer Tooling

> [!info] References
> **Spec**: [[ci-tooling/spec]]

## 1. Architecture

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Task runner | mise, one task per CI check | One definition for CI and contributors |
| Rust | rustup via `dtolnay/rust-toolchain` | Stable, nightly rustfmt and MSRV stay as before |
| ruff, biome, maturin, pytest | `uv.lock` and `pnpm-lock.yaml`, run through `uv run --locked` and `pnpm run` | One pin per tool |
| Matrix legs | One mise environment per non-default version | Lock file per environment |
| `ci` aggregate | Sequential | Parallel cargo and pnpm installs race |

## 2. Project Structure

```
.config/mise/{config.toml,config.<env>.toml,mise.lock,mise.<env>.lock}
.github/workflows/{ci,copilot-setup-steps,release}.yml
```

## 3. Testing Strategy

The checks are their own test. `actionlint` for workflows.

## 4. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `mise run ci` | Rust stable, nightly rustfmt, 1.100.0 toolchains; tools installed | Exit 0 only if every listed task passed | Concurrent runs in one checkout |
| `mise run semver` | `BASE_SHA` (default `origin/main`) reachable; `RELEASE_TYPE` default `minor` | Public API checked against the baseline | Shallow clone without the base |
| `mise run check:node-generated` | `build:node` ran | Fails if `index.js` or `index.d.ts` changed | none |
| `dependabot-automerge.yml` | `main` ruleset requires `CI Success` | Auto-merge enabled only as FR-008 allows | Ruleset without the required check |
| `release.yml` publish jobs | Push of a `v*` tag | Publish; skipped for every other event | none |

## 5. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| mise is a new trusted CI component | Supply-chain exposure | Pinned binary hash, locked checksums |
| Tool pins are not bumped by Dependabot | Stale tools | `mise outdated`, then `mise lock` per environment |
| Post-quantum gap of provenance checks and downloads | See NFR-SEC-001 | Tracked in #692 |

## See Also

- [[MOC-specs]]
