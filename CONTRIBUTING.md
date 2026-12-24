# Contributing to feedparser-rs

Thank you for your interest in contributing to feedparser-rs! This document provides guidelines and instructions for contributing.

## Code of Conduct

This project follows the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct). Please be respectful and constructive in all interactions.

## Getting Started

### Prerequisites

- [rustup](https://rustup.rs) with Rust 1.100.0 or later (edition 2024)
- [mise](https://mise.jdx.dev) for tasks and the other tools: Node.js, pnpm, Python, uv, cargo-deny, cargo-nextest, cargo-llvm-cov, cargo-semver-checks and gitleaks. Versions are pinned in [`.config/mise/`](.config/mise/)

### Setup

1. Fork and clone the repository:

   ```bash
   git clone https://github.com/YOUR_USERNAME/feedparser-rs.git
   cd feedparser-rs
   ```

2. Install the Rust toolchains that mise does not manage:

   ```bash
   rustup toolchain install stable --component clippy
   rustup toolchain install nightly --component rustfmt
   rustup toolchain install 1.100.0
   rustup component add llvm-tools  # only for coverage
   ```

3. Install the locked tools:

   ```bash
   mise trust
   mise install --locked
   ```

4. Verify the setup:

   ```bash
   mise run ci
   ```

`mise run ci` runs the CI checks one after another; `mise tasks ls` lists the single tasks. Its `semver` task compares the public API with `origin/main`; set `BASE_SHA` to use another revision, and `RELEASE_TYPE=major` for a breaking change.

## Development Workflow

### Branch Naming

Use descriptive branch names:

- `feat/feature-name` — New features
- `fix/issue-description` — Bug fixes
- `docs/what-changed` — Documentation updates
- `refactor/what-changed` — Code refactoring
- `test/what-tested` — Test additions

### Making Changes

1. Create a new branch from `main`:

   ```bash
   git checkout -b feat/your-feature
   ```

2. Make your changes, following the [code style guidelines](#code-style).

3. Run checks before committing:

   ```bash
   mise run fmt
   mise run lint:clippy
   mise run test:rust
   ```

4. Commit your changes with a clear message:

   ```bash
   git commit -m "feat: add support for XYZ"
   ```

### Commit Message Format

Follow [Conventional Commits](https://www.conventionalcommits.org/):

- `feat:` — New feature
- `fix:` — Bug fix
- `docs:` — Documentation only
- `style:` — Formatting, no code change
- `refactor:` — Code change that neither fixes a bug nor adds a feature
- `test:` — Adding or updating tests
- `chore:` — Maintenance tasks

Examples:

```
feat: add JSON Feed 1.1 support
fix: handle malformed RSS dates correctly
docs: update installation instructions
test: add tests for Atom parsing edge cases
```

## Specifications

Specifications live only in the root [`specs/`](specs/) folder. Start at the index, [`specs/MOC-specs.md`](specs/MOC-specs.md).

Every change that adds or alters functionality updates the affected specification in the same pull request. Specification files are created and edited only by the `sdd` agent (`sdd-orchestrator`), so do not edit them by hand.

If you do not have this agent, describe the functional changes and any deviations from the current specification in your pull request description. A maintainer runs the `sdd` agent to update the specification before the merge.

## Code Style

### Rust

- Run `mise run fmt` before committing
- All code must pass `mise run lint:clippy` without warnings
- `unsafe_code` is denied workspace-wide and the workspace contains no `unsafe` blocks; `feedparser-rs-core` and `feedparser-rs-py` also set `#![forbid(unsafe_code)]`
- Public types are `#[non_exhaustive]`: `#![warn(clippy::exhaustive_structs, clippy::exhaustive_enums)]` in `feedparser-rs-core` flags new ones that are not. Add `#[non_exhaustive]` and a `new` constructor or `with_*` builders, or an `#[expect(.., reason = "..")]` that explains why the type is deliberately closed
- Follow [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- Use `thiserror` for error types
- Prefer `&str` over `String` in function parameters where possible
- Document all public APIs with doc comments

### Warnings and Lint Suppressions

`.cargo/config.toml` sets `build.warnings = "deny"`, so a warning fails every local Cargo build. While a change is still in progress, relax this for one command:

```bash
CARGO_BUILD_WARNINGS=warn cargo build
```

To suppress a lint, use `expect` with a reason, so the suppression is reported once it is no longer needed:

```rust
#[expect(clippy::needless_pass_by_value, reason = "signature required by the caller")]
```

Use `#[allow(.., reason = "..")]` only where `expect` cannot be fulfilled, for example in some feature or target configurations, or on code that a macro copies the attribute onto. `unwrap`, `expect`, and `panic!` are allowed in tests without a suppression (see `clippy.toml`).

### Documentation

- All public items must have documentation
- Include examples in doc comments where helpful
- Keep documentation in English

### Testing

- Write tests for new functionality
- Ensure all tests pass (see [Running Tests](#running-tests))
- Add test fixtures to `tests/fixtures/` for new feed formats

## Pull Request Process

1. **Update documentation** — If your change affects the API, update relevant docs.

2. **Add tests** — All new features and bug fixes should have tests.

3. **Run all checks**:

   ```bash
   mise run ci
   ```

4. **Create the pull request** with:
   - Clear title following commit message format
   - Description of what changed and why
   - Reference to related issues (e.g., "Fixes #123")

5. **Address review feedback** — Respond to comments and make requested changes.

### PR Checklist

- [ ] Code follows the project style guidelines
- [ ] All tests pass (`mise run test:rust`, `test:doc`, `test:python`, `test:node`)
- [ ] Linting passes (`mise run fmt:check`, `lint:clippy`, `lint:doc`, `lint:python`, `lint:node`)
- [ ] Documentation updated if needed
- [ ] CHANGELOG.md updated for notable changes
- [ ] Public API breaks carry the `breaking-change` label

## Testing

### Running Tests

```bash
# Rust tests and doctests
mise run test:rust
mise run test:doc

# Binding tests
mise run test:python
mise run test:node

# Another Python (py311-py314, py314t, py315t) or Node.js 24
MISE_ENV=py311 mise run test:python
MISE_ENV=node24 mise run test:node

# With coverage
mise run coverage:rust
mise run coverage:python
mise run coverage:node
```

The first use of another environment needs `MISE_ENV=<env> mise install --locked`.

### Test Fixtures

Test feeds are located in `tests/fixtures/`. When adding support for new feed quirks:

1. Add a minimal test fixture demonstrating the issue
2. Add a test that uses the fixture
3. Implement the fix
4. Verify the test passes

## Public API Compatibility

The `Semver Checks` CI job runs `cargo-semver-checks` on `feedparser-rs` against the pull request's base commit. Without the `breaking-change` label the pull request may add API but must not break it. A pull request that breaks the public API needs the `breaking-change` label, a `!` in the commit type (for example `fix!:`) and a `**Breaking**` entry in `CHANGELOG.md`. The job runs when the core crate, the CI configuration or the root manifests change.

## Formal Proofs

`formal/` holds a Lean 4 model of the SSRF classifier, host check and resolver filter, proofs against the IANA special-purpose registries, and an oracle that the Rust code is compared with. CI runs it when the classifier, the resolver or `formal/` changes.

```bash
mise run formal        # build, differential tests and proof gate
mise run formal:diff   # differential tests only; PROPTEST_CASES sets the case count
```

The theorem statements in `formal/Ssrf/Spec/`, the model and `formal/Extracted/Spec/` are approved by a maintainer; a change to them needs a new approval record. `formal/Extracted/` proves that the Rust functions extracted with Charon and Aeneas equal the model. After a change to `classify_v4` or `classify_v6`, regenerate the extraction:

```bash
formal/Extracted/scripts/fetch-tools.sh      # once
formal/Extracted/scripts/extract.sh --update
cd formal/Extracted && lake exe cache get    # about 7 GB of Mathlib
scripts/check-axioms.sh
```

The L3 check trusts its downloads: it replays the exported proofs through the kernel, but loads their imports, Mathlib from the public cache among them, as compiled `.olean` files. A corrupted or poisoned cache could make the L3 result wrong. Shipped code is not affected, and the L2 proofs do not use Mathlib.

## Fuzzing

The `fuzz/` crate holds [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets. It is outside the workspace and needs a nightly toolchain:

```bash
rustup toolchain install nightly-2026-11-12
cargo install cargo-fuzz --version 0.13.2
```

| Target | Exercises |
|--------|-----------|
| `parse_bytes` | Parsing arbitrary bytes |
| `parse_with_limits` | Parsing under strict `ParserLimits` |
| `detect_format` | Format detection |
| `date_parsing` | `parse_date` |
| `sanitize` | HTML sanitization |
| `encoding` | Decoding with an HTTP hint; input is a `Content-Type` line, a newline, then the body |

Each target has committed seeds in `fuzz/seeds/<target>/`. Run a target from the repository root. The first directory receives the generated corpus; the others are read-only seeds:

```bash
mkdir -p fuzz/corpus/parse_bytes
cargo +nightly-2026-11-12 fuzz run parse_bytes fuzz/corpus/parse_bytes \
    fuzz/seeds/parse_bytes tests/fixtures crates/feedparser-rs-core/tests/fixtures -- -max_total_time=60
```

All targets except `date_parsing` also read the two test fixture directories. `date_parsing` uses only its own seeds:

```bash
mkdir -p fuzz/corpus/date_parsing
cargo +nightly-2026-11-12 fuzz run date_parsing fuzz/corpus/date_parsing \
    fuzz/seeds/date_parsing -- -max_total_time=60
```

To reproduce a crash, pass the saved input to the same target:

```bash
cargo +nightly-2026-11-12 fuzz run <target> fuzz/artifacts/<target>/<file>
```

CI runs each target for 60 seconds on pull requests that touch the core crate, the fuzz crate, the shared fixtures, the root manifests, or the workflow itself, and for 900 seconds weekly. The fuzz workflow is not a required check.

## Reporting Issues

### Bug Reports

Include:

- feedparser-rs version
- Rust/Python/Node.js version
- Minimal reproduction case
- Expected vs actual behavior
- Sample feed (if applicable, sanitized of sensitive data)

### Feature Requests

- Check existing issues first
- Describe the use case
- Explain why existing features don't solve the problem

## Architecture Overview

```
feedparser-rs/
├── crates/
│   ├── feedparser-rs-cli/     # fprs command line tool
│   ├── feedparser-rs-core/    # Core Rust parser
│   ├── feedparser-rs-formal-tests/  # Differential tests against the Lean oracle
│   ├── feedparser-rs-node/    # Node.js bindings (napi-rs)
│   └── feedparser-rs-py/      # Python bindings (PyO3)
├── formal/                    # Lean 4 model and proofs
├── tests/
│   └── fixtures/              # Test feed files
└── benchmarks/                # Performance benchmarks
```

### Core Crate Structure

- `src/lib.rs` — Public API
- `src/parser/` — Format-specific parsers (RSS, Atom, JSON Feed)
- `src/types/` — Data structures
- `src/util/date.rs` — Date parsing
- `src/util/sanitize.rs` — HTML sanitization
- `src/util/encoding.rs` — Character encoding detection

## Release Process

Releases are automated via GitHub Actions. Maintainers tag releases following [Semantic Versioning](https://semver.org/):

- MAJOR: Breaking API changes
- MINOR: New features, MSRV increases
- PATCH: Bug fixes, documentation

Before 1.0.0, a breaking change bumps the MINOR version. For a release:

1. Bump the version in every manifest (workspace `Cargo.toml`, including the `feedparser-rs` entry of `[workspace.dependencies]`, `crates/feedparser-rs-node/package.json`, `crates/feedparser-rs-py/pyproject.toml`) and refresh the lockfiles.
2. Move the `[Unreleased]` entries of `CHANGELOG.md` under the new version.
3. Regenerate the Node.js bindings and commit the diff, because `index.js` embeds the version and the `test-node-verify-generated` CI job fails otherwise:

   ```bash
   cd crates/feedparser-rs-node && pnpm install --frozen-lockfile && pnpm run build
   git add index.js index.d.ts
   ```

4. Check that the MSRV still holds: `cargo +1.100.0 check --workspace`.

## Getting Help

- Open an issue for bugs or feature requests
- Start a discussion for questions

## License

By contributing, you agree that your contributions will be licensed under the same terms as the project (MIT OR Apache-2.0).
