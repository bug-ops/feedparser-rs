---
applyTo: "crates/feedparser-rs-core/src/types/**"
---

# Type Definitions Instructions

## Core Principles

### API Compatibility is CRITICAL

All type definitions MUST match Python feedparser's field names and behavior exactly. This is a drop-in replacement, not a new API.

**Python feedparser field names → Rust field names (MUST BE IDENTICAL)**

```python
# Python feedparser
d.feed.title            # NOT d.feed.name or d.feed.heading
d.feed.link             # NOT d.feed.url
d.entries[0].summary    # NOT d.entries[0].description
d.entries[0].published_parsed  # NOT d.entries[0].publication_date
```

**Always verify against Python feedparser documentation**: https://feedparser.readthedocs.io/

### Design Philosophy

1. **Tolerant by Design**: All fields are `Option<T>` or `Vec<T>` (feeds often have missing data)
2. **Flat Structure**: Avoid deep nesting (matches Python feedparser's dict-like access)
3. **Value Types**: Own the data (`String`, `SmallString`), never borrow with `&str`; URL values use the `Url` newtype, which blanks unacceptable schemes
4. **Standard Types**: Use `jiff::Timestamp` for dates, not custom types
5. **`#[non_exhaustive]`**: Every public struct and enum carries it (`clippy::exhaustive_structs` and `exhaustive_enums` warn otherwise); give structs `Default` or a `new` constructor, and give option types `with_*` builders

## Type Categories

The source is the reference for field lists; do not copy them here.

| File | Contents |
|------|----------|
| `types/feed.rs` | `ParsedFeed`, `FeedMeta` |
| `types/entry.rs` | `Entry` |
| `types/common.rs` | `Url`, `MimeType`, `Email`, `TextConstruct`, `Link`, `Person`, `Tag`, `Image`, `Enclosure`, `Content`, `Source` |
| `types/podcast.rs` | iTunes and Podcast 2.0 types |
| `types/version.rs` | `FeedVersion` |

**Rules:**
- NEVER remove `bozo` or `bozo_exception` (core to tolerant parsing)
- NEVER rename fields without checking Python feedparser compatibility
- Data fields are public, because the bindings read them
- Every URL field is `Url` or `Option<Url>`, never `String`
- Optional text is `Option<String>` or `Option<SmallString>`; collections are `Vec<T>`
- Namespace extensions go in separate fields (`itunes`, `podcast`, etc.)

### Version Enum

`FeedVersion::as_str()` MUST return Python feedparser-compatible strings: `rss090`, `rss091n`, `rss091u`, `rss092`, `rss093`, `rss094`, `rss` (unknown RSS version), `rss10`, `rss20`, `atom03`, `atom10`, `json10`, `json11`, and the empty string for `Unknown`.

## Design Patterns

### Setters and Constructors

Provide setters and constructors for common patterns, such as `FeedMeta::set_title`, `FeedMeta::set_alternate_link`, `Link::alternate` and `TextConstruct::html`. Constructors accept `impl Into<Url>` for URLs.

## Bounded Collections (DoS Protection)

**Located in:** `types/generics.rs`

`LimitedCollectionExt` bounds collection growth. `try_push_limited` returns `false` when the limit is reached.

```rust
// CORRECT - bounded growth
if !feed.entries.try_push_limited(entry, limits.max_entries) {
    feed.bozo = true;
    feed.bozo_exception = Some(format!("Entry limit exceeded: {}", limits.max_entries));
}

// WRONG - unbounded growth (DoS risk)
feed.entries.push(entry);
```

## Serialization Support

Result types derive `Serialize` and `Deserialize` behind the `serde` feature (off by default): `#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]`. `Url` always implements both, and deserialization applies its scheme check.

## Documentation Requirements

### Every Public Type Must Have Doc Comments

```rust
/// Represents a parsed RSS/Atom feed with metadata and entries.
///
/// This is the main result type returned by `parse()`. It corresponds to
/// Python feedparser's `FeedParserDict`.
///
/// # Fields
///
/// * `bozo` - Set to `true` if parsing encountered errors but continued
/// * `bozo_exception` - Description of the parsing error, if any
/// * `version` - Detected feed format (e.g., "rss20", "atom10")
pub struct ParsedFeed {
    // ...
}
```

### Explain Field Semantics

```rust
/// Link relationship type.
///
/// Common values:
/// * `"alternate"` - Main content link (HTML page)
/// * `"enclosure"` - Media attachment (podcast episode, video)
/// * `"self"` - Feed's canonical URL
/// * `"related"` - Related resource
pub rel: Option<String>,
```

## Testing Requirements

```rust
#[test]
fn test_parsed_feed_default() {
    let feed = ParsedFeed::default();
    assert!(!feed.bozo);
    assert_eq!(feed.version.as_str(), "");
}
```

## Common Pitfalls

### Don't Break API Compatibility

```rust
// ❌ WRONG - Field name doesn't match Python feedparser
pub struct Entry {
    pub description: Option<String>,  // Should be "summary"
}

// ✅ CORRECT
pub struct Entry {
    pub summary: Option<String>,  // Matches feedparser
}
```

### Don't Use References in Struct Fields

```rust
// ❌ WRONG - Lifetime complexity, doesn't work with Python bindings
pub struct FeedMeta<'a> {
    pub title: Option<&'a str>,
}

// ✅ CORRECT - Owned data
pub struct FeedMeta {
    pub title: Option<String>,
}
```

### Don't Use Custom Date Types

```rust
// ❌ WRONG - Custom type not compatible with the jiff ecosystem
pub struct CustomDateTime {
    year: i32,
    month: u32,
    // ...
}

// ✅ CORRECT - Use jiff
use jiff::Timestamp;
pub published: Option<Timestamp>,
```

### Don't Make Fields Private

```rust
// ❌ WRONG - Python bindings need access
pub struct FeedMeta {
    title: Option<String>,  // Private
}

// ✅ CORRECT
pub struct FeedMeta {
    pub title: Option<String>,  // Public
}
```

## References

- Python feedparser field names: https://feedparser.readthedocs.io/en/latest/reference.html
- Atom text constructs (RFC 4287 §3.1): https://www.rfc-editor.org/rfc/rfc4287#section-3.1
- RSS 2.0 element list: https://www.rssboard.org/rss-specification
- iTunes podcast tags: https://help.apple.com/itc/podcasts_connect/#/itcb54353390
- Podcast 2.0 namespace: https://github.com/Podcastindex-org/podcast-namespace
