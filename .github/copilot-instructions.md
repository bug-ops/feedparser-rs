# feedparser-rs GitHub Copilot Instructions

## Project Mission

High-performance RSS/Atom/JSON Feed parser in Rust with Python (PyO3) and Node.js (napi-rs) bindings. This is a drop-in replacement for Python's `feedparser` library with 10-100x performance improvement.

**CRITICAL**: API compatibility with Python feedparser is the #1 priority. Field names, types, and behavior must match exactly.

**MSRV:** Rust 1.100.0 | **Edition:** 2024 | **License:** MIT/Apache-2.0

## Specifications (MANDATORY)

- Specifications live only in the root `specs/` folder; start at `specs/MOC-specs.md`. Never create them under `.local/` or elsewhere.
- Specification files are created and edited only by the `sdd` agent (`sdd-orchestrator`). Other agents and contributors' assistants do not edit them; they hand the list of changes and deviations to the `sdd` agent.
- Every change that creates or alters functionality updates the affected specification in the same pull request (`specs/<capability>/changes/<change-slug>.md`, merged into `spec.md` before merge; a new capability gets its own folder with `spec.md`, `plan.md`, `tasks.md`).
- Tick a task in `tasks.md` only when it is implemented and verified.

## Architecture Overview

### Workspace Structure
- **`crates/feedparser-rs-core`** — Pure Rust parser. All parsing logic lives here. NO dependencies on other workspace crates.
- **`crates/feedparser-rs-py`** — Python bindings via PyO3/maturin. Depends on core.
- **`crates/feedparser-rs-node`** — Node.js bindings via napi-rs. Depends on core.

### Parser Pipeline
1. **Format Detection** (`parser/detect.rs`) — Identifies RSS 0.9x/1.0/2.0, Atom 0.3/1.0, or JSON Feed 1.0/1.1
2. **Parsing** — Routes to `parser/rss.rs`, `parser/atom.rs`, or `parser/json.rs`
3. **Namespace Extraction** — Handlers in `namespace/` process iTunes, Dublin Core, Media RSS, Podcast 2.0
4. **Tolerant Error Handling** — Returns `ParsedFeed` with `bozo` flag set on errors, continues parsing

## Idiomatic Rust & Performance

### Type Safety First
- Prefer strong types over primitives: `FeedVersion` enum, not `&str`
- Use `Option<T>` and `Result<T, E>` — never sentinel values
- Leverage generics and trait bounds for reusable code:
```rust
fn collect_limited<T, I: Iterator<Item = T>>(iter: I, limit: usize) -> Vec<T> {
    iter.take(limit).collect()
}
```

### Zero-Cost Abstractions
- Use `&str` over `String` in function parameters
- Prefer iterators over index-based loops: `.iter().filter().map()`
- Use `Cow<'_, str>` when ownership is conditionally needed
- Avoid allocations in hot paths — reuse buffers where possible

### Edition 2024 Features
- Use `gen` blocks for custom iterators where applicable
- Leverage improved async patterns for HTTP module
- Apply new lifetime elision rules for cleaner signatures

### Safety Guidelines
- `unsafe_code = "deny"` at the workspace level (napi-derive emits `allow(unsafe_code)`, so `forbid` would break the node crate); the workspace contains no `unsafe` blocks, and `#![forbid(unsafe_code)]` is set in `feedparser-rs-core` and `feedparser-rs-py`. An unavoidable use needs a scoped `#[expect(unsafe_code, reason = "..")]`
- Warnings fail every Cargo build (`build.warnings = "deny"` in `.cargo/config.toml`)
- Suppress lints with `#[expect(lint, reason = "..")]`, not a bare `#[allow]`
- `clippy::string_slice` and `clippy::unreachable` are denied
- All public APIs must have doc comments (`#![warn(missing_docs)]`)
- Use `thiserror` for error types with proper `#[error]` attributes

## Critical Conventions

### Error Handling: Bozo Pattern (MANDATORY)
**Never panic or return errors for malformed input.** Set `bozo = true` and continue:
```rust
match parse_date(&text) {
    Some(dt) => entry.published = Some(dt),
    None => {
        feed.bozo = true;
        feed.bozo_exception = Some(format!("Invalid date: {text}"));
        // Continue parsing!
    }
}
```

### API Compatibility with Python feedparser
Field names must match `feedparser` exactly: `feed.title`, `entries[0].summary`, `version` returns `"rss20"`, `"atom10"`

### XML Parsing with quick-xml
Use tolerant mode — no strict validation:
```rust
let mut reader = Reader::from_reader(data);
reader.config_mut().trim_text(true);
// Do NOT enable check_end_names — tolerance over strictness
```

## Development Commands

Tools and tasks are defined in `.config/mise/config.toml` and run with [mise](https://mise.jdx.dev) (`mise install --locked`); Rust itself comes from rustup.

| Command | Purpose |
|---------|---------|
| `mise run fmt` | Format Rust, Python and Node.js sources |
| `mise run lint:clippy` | Lint the whole workspace, py bindings included |
| `mise run test:rust` | Rust tests (nextest) |
| `mise run test:python` / `test:node` | Build and test the bindings |
| `mise run msrv` | Verify MSRV 1.100.0 compatibility |
| `mise run ci` | Every CI check, sequentially |
| `cargo bench -p feedparser-rs` | Criterion benchmarks |

### Bindings
```bash
# Python
cd crates/feedparser-rs-py && maturin develop && pytest tests/ -v

# Node.js
cd crates/feedparser-rs-node && pnpm install && pnpm build && pnpm test
```

## Testing Patterns

Use `include_str!()` for fixtures in `tests/fixtures/`:
```rust
#[test]
fn test_rss20_basic() {
    let xml = include_str!("../../tests/fixtures/rss/example.xml");
    let feed = parse(xml.as_bytes()).unwrap();
    assert!(!feed.bozo);
}
```

Always verify malformed feeds set bozo but still parse:
```rust
#[test]
fn test_malformed_sets_bozo() {
    let xml = b"<rss><channel><title>Broken</title></rss>";
    let feed = parse(xml).unwrap();
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("Broken")); // Still parsed!
}
```

## Security Requirements

### SSRF Protection (CRITICAL for HTTP Module)
Block these URL patterns before fetching:
- Localhost/loopback: `127.0.0.1`, `[::1]`, `localhost`
- Private networks: `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`
- Link-local: `169.254.0.0/16` (AWS/GCP metadata endpoints), `fe80::/10`
- Special addresses: `0.0.0.0/8`, `255.255.255.255`, `::/128`

Always validate URLs through `is_safe_url()` before HTTP requests.

### XSS Protection (HTML Sanitization)
Use `ammonia` for HTML content from feeds:
- Allowed tags: the `SAFE_TAGS` list in `crates/feedparser-rs-core/src/util/sanitize.rs` (text formatting, structure, headings, lists, tables, quotes, `pre`, `img`)
- Enforce `rel="nofollow noopener noreferrer"` on links
- Allow only `http`, `https`, `mailto` URL schemes
- Never pass raw HTML to Python/Node.js bindings without sanitization

### DoS Protection
Apply limits via `ParserLimits`:
- `max_feed_size_bytes`: Default 100 MiB
- `max_nesting_depth`: Default 100 levels
- `max_entries`: Default 10,000 items
- `max_text_length`: Default 10 MiB per text field
- `max_attribute_length`: Default 64 KiB per attribute

## Code Quality Standards

### Function Length Guidelines
- **Target**: Functions should be <50 lines
- **Maximum**: NEVER exceed 100 lines
- **If >50 lines**: Extract inline logic to helper functions

Example refactoring pattern:
```rust
// Before: 200+ line function
fn parse_channel(...) {
    match tag {
        b"itunes:category" => { /* 80 lines inline */ }
        // ...
    }
}

// After: Delegate to helpers
fn parse_channel(...) {
    let namespace = classify(qname, ITEM_NAMESPACES, |p| xml.reader.namespace_of(p));
    match core_name(qname, &namespace) {
        "title" => { /* core elements */ }
        _ => dispatch_feed_namespace(xml, base, namespace, element, feed, depth, form)?,
    }
}
```

### Documentation Requirements
All public APIs must have doc comments:
```rust
/// Parses an RSS/Atom feed from bytes.
///
/// # Arguments
/// * `data` - Raw feed content as bytes
///
/// # Returns
/// Returns `ParsedFeed` with extracted metadata. If parsing encounters errors,
/// `bozo` flag is set to `true` and `bozo_exception` contains the error description.
///
/// # Examples
/// ```
/// let xml = b"<rss version=\"2.0\">...</rss>";
/// let feed = parse(xml)?;
/// assert_eq!(feed.version, FeedVersion::Rss20);
/// ```
pub fn parse(data: &[u8]) -> Result<ParsedFeed> { ... }
```

### Inline Comments
Minimize inline comments. Use comments ONLY for:
1. **Why** decisions (not **what** the code does)
2. Non-obvious constraints or workarounds
3. References to specifications (RFC 4287 section 4.1.2, etc.)

## Commit & Branch Conventions
- Branch: `feat/`, `fix/`, `docs/`, `refactor/`, `test/`
- Commits: [Conventional Commits](https://conventionalcommits.org/)
- Never mention "Claude" or "co-authored" in commit messages

## What NOT to Do
- ❌ Don't use `.unwrap()` or `.expect()` in parser code — use bozo pattern
- ❌ Don't add dependencies without workspace-level declaration in root `Cargo.toml`
- ❌ Don't drop `--exclude feedparser-rs-py` from workspace-wide test, doc, or coverage commands (clippy includes the crate)
- ❌ Don't break API compatibility with Python feedparser field names
- ❌ Don't panic on malformed feeds — set `bozo = true` and continue parsing
- ❌ Don't fetch URLs without SSRF validation (`is_safe_url()`)
- ❌ Don't pass raw HTML to bindings without sanitization (`sanitize_html()`)
- ❌ Don't create functions >100 lines — extract helpers
- ❌ Don't use generic names like `utils`, `helpers`, `common` for modules
- ❌ Don't add emojis to code or comments
