# feedparser-rs

[![Crates.io](https://img.shields.io/crates/v/feedparser-rs)](https://crates.io/crates/feedparser-rs)
[![docs.rs](https://img.shields.io/docsrs/feedparser-rs)](https://docs.rs/feedparser-rs)
[![PyPI](https://img.shields.io/pypi/v/feedparser-rs)](https://pypi.org/project/feedparser-rs/)
[![npm](https://img.shields.io/npm/v/feedparser-rs)](https://www.npmjs.com/package/feedparser-rs)
[![CI](https://img.shields.io/github/actions/workflow/status/bug-ops/feedparser-rs/ci.yml?branch=main)](https://github.com/bug-ops/feedparser-rs/actions)
[![codecov](https://codecov.io/gh/bug-ops/feedparser-rs/graph/badge.svg)](https://codecov.io/gh/bug-ops/feedparser-rs)
[![MSRV](https://img.shields.io/badge/MSRV-1.100.0-blue)](https://blog.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue)](LICENSE-MIT)

High-performance RSS/Atom/JSON Feed parser written in Rust, with Python and Node.js bindings. A drop-in replacement for Python [feedparser](https://github.com/kurtmckee/feedparser) that is 90-100x faster.

## Features

- **Multi-format support** -- RSS 0.9x, 1.0, 2.0 / Atom 0.3, 1.0 / JSON Feed 1.0, 1.1
- **Tolerant parsing** -- Handles malformed feeds gracefully with the `bozo` flag pattern, propagated at both feed and entry level; recovers items after a bare `&`, an unclosed element or truncated JSON Feed
- **HTML sanitization** -- values typed as HTML or XHTML are sanitized by default to strip dangerous markup, keeping RSS text that only looks like markup as escaped text (`text/plain` values are returned raw, so escape them before rendering); unacceptable URL schemes are blanked
- **HTTP fetching** -- Built-in URL fetching with compression (gzip, deflate, brotli) and conditional GET (ETag/Last-Modified)
- **Podcast support** -- iTunes and Podcast 2.0 namespace extensions, including `podcast:value`/`valueTimeSplit` (feed- and item-level), `podcast:chat`, and `podcast:podping`
- **JSON Feed extension objects** -- generic capture of spec-sanctioned underscore-prefixed custom objects (e.g. `_cast`) at feed- and item-level and on authors, attachments and hubs, exposed as `json_extensions`
- **Security** -- DoS protection via `ParserLimits` (including per-collection limits), SSRF protection, input size validation, bounded HTTP response bodies
- **Multi-language bindings** -- Native Python (PyO3) and Node.js (napi-rs) bindings
- **feedparser drop-in** -- Dict-style access, field aliases, same API patterns as Python feedparser
- **Command line tool** -- `fprs` prints feeds as bounded JSON for coding agents, with an [agent skill](skills/reading-feeds/SKILL.md)

## Supported Formats

| Format | Versions | Status |
|--------|----------|--------|
| RSS | 0.90, 0.91, 0.92, 0.93, 0.94, 1.0, 2.0 | Full support |
| Atom | 0.3, 1.0 | Full support |
| JSON Feed | 1.0, 1.1 | Full support |

RSS version strings: `rss090` (Netscape RDF feeds only), `rss091n`, `rss091u`, `rss092`, `rss093`, `rss094`, `rss20` (also for any `2.x`) and `rss` (a missing `version` attribute, `0.90` on `<rss>`, or any other `version` value); RSS 1.0 reports `rss10`.

### Namespace Extensions

| Namespace | Description |
|-----------|-------------|
| Dublin Core | Creator, date, rights metadata |
| Content | Encoded HTML content |
| Media RSS | Media attachments and metadata (`media:content`, `media:thumbnail`, `media:title`, `media:description`, `media:credit`, `media:copyright`, `media:rating`, `media:keywords`) |
| iTunes | Podcast metadata (author, duration, explicit) |
| Podcast 2.0 | Chapters, transcripts, funding, value/valueTimeSplit, chat, podping |
| Syndication | Update schedule (period, frequency, base) |
| GeoRSS | Geographic location data (Simple: point, line, polygon, box; GML profile: `gml:Point`/`LineString`/`Polygon`/`Envelope`/`MultiSurface` with `srsName` axis normalization) |
| Creative Commons | License information with `rel="license"` links |
| Slash | Comment count (`slash:comments`) |
| WFW | Comment feed URL (`wfw:commentRss`) |
| Atom Threading (thr:) | In-reply-to, reply count, reply datetime (RFC 4685) |

Podcast 2.0 elements are read from RSS 2.0, RSS 1.0 and Atom feeds, under any prefix bound to the namespace URI.

## Installation

### Rust

```bash
cargo add feedparser-rs
```

Or add to your `Cargo.toml`:

```toml
[dependencies]
feedparser-rs = "0.9"
```

> [!IMPORTANT]
> Requires Rust 1.100.0 or later (edition 2024).

### Python

```bash
pip install feedparser-rs
```

> [!NOTE]
> Requires Python 3.11 or later.

### Node.js

```bash
npm install feedparser-rs
# or
pnpm add feedparser-rs
```

> [!NOTE]
> Requires Node.js 18 or later.

### Command line

```bash
cargo install feedparser-rs-cli
fprs fetch 'https://example.com/feed.xml'
```

See [`feedparser-rs-cli`](crates/feedparser-rs-cli) for the commands and the JSON they print.

## Usage

> [!IMPORTANT]
> Values typed `text/html` or `application/xhtml+xml` are sanitized by default (matching Python feedparser's sanitizer). Use `parse_with_options`/`parseWithOptions`/`parse(..., sanitize_html=False)` to opt out for fully-trusted feed sources.
>
> Values typed `text/plain` (values without markup, Atom text without `type`, JSON Feed `title`, `description` (the feed subtitle) and `summary`) are returned raw. Escape them before rendering as HTML. `javascript:`, `data:` and other unacceptable URL schemes are blanked in every URL field.

### Rust

```rust
use feedparser_rs::parse;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let xml = r#"
        <?xml version="1.0"?>
        <rss version="2.0">
            <channel>
                <title>Example Feed</title>
                <link>https://example.com</link>
                <item>
                    <title>First Post</title>
                    <link>https://example.com/post/1</link>
                </item>
            </channel>
        </rss>
    "#;

    let feed = parse(xml.as_bytes())?;

    println!("Version: {}", feed.version.as_str());  // "rss20"
    println!("Title: {:?}", feed.feed.title);
    println!("Entries: {}", feed.entries.len());

    for entry in &feed.entries {
        println!("  - {:?}", entry.title);
    }

    Ok(())
}
```

#### Fetching from URL

```rust
use feedparser_rs::parse_url;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let feed = parse_url("https://example.com/feed.xml", None, None, None)?;
    println!("Fetched {} entries", feed.entries.len());
    Ok(())
}
```

> [!TIP]
> Use `parse_url` for URL fetching with automatic compression handling (gzip, deflate, brotli) and conditional GET via the `etag`/`modified` parameters.

#### Full control with `ParseOptions`

```rust
use feedparser_rs::{parse_with_options, ParseOptions, ParserLimits};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let xml = b"<rss version=\"2.0\"><channel><title>Example</title></channel></rss>";

    // `ParseOptions` and `ParserLimits` are #[non_exhaustive]: build them with `with_*`
    let options = ParseOptions::default()
        .with_sanitize_html(false) // Trust this feed source
        .with_resolve_relative_uris(true)
        .with_limits(ParserLimits::strict().with_max_entries(500));

    let feed = parse_with_options(xml, &options)?;
    Ok(())
}
```

`parse_url_with_options` is the URL-fetching counterpart. See [`feedparser-rs-core`](crates/feedparser-rs-core) for details.

### Python

```python
import feedparser_rs as feedparser  # Drop-in replacement

# Parse from bytes, string, file-like object, or URL (auto-detected)
d = feedparser.parse(b'<rss>...</rss>')
d = feedparser.parse('https://example.com/feed.xml')  # URL auto-detected

# Attribute-style access
print(d.version)       # 'rss20'
print(d.feed.title)
print(d.bozo)          # True if parsing had issues

# Dict-style access (feedparser-compatible)
print(d['feed']['title'])
print(d['entries'][0]['link'])

# Deprecated field aliases work
print(d.feed.description)  # -> d.feed.subtitle
print(d.channel.title)     # -> d.feed.title
```

> [!NOTE]
> Python bindings offer feedparser compatibility: dict-style access, the mapping protocol, field aliases, `time.struct_time` date fields, and pickle/deepcopy of results. Free-threaded Python is supported. See the [Python README](crates/feedparser-rs-py/README.md).

### Node.js

```javascript
import { parse, parseUrl } from 'feedparser-rs';

// Parse from string
const feed = parse('<rss version="2.0">...</rss>');
console.log(feed.version);  // 'rss20'
console.log(feed.feed.title);
console.log(feed.entries.length);

// Fetch from URL (returns a Promise; runs off the event loop)
const remoteFeed = await parseUrl('https://example.com/feed.xml');
```

See [Node.js API documentation](crates/feedparser-rs-node/README.md) for complete reference.

## Upgrading to 0.9

0.9 is a breaking release. Check these points when you move from 0.8:

**All packages**

- **Text types follow the markup.** Plain values, including Atom text without `type`, JSON Feed text and RSS copyright, image and textinput fields, are unescaped `text/plain` and are not sanitized. Escape them before you render them. Sanitized child markup is kept as `xhtml`.
- **Lookalike text in RSS** (`Vec<Title>`, `if x<y`) is escaped instead of stripped.
- **URL schemes.** `javascript:`, `data:` and other unacceptable schemes are blanked everywhere, also with sanitization off. A blanked link or enclosure is not stored.
- **Relative URLs.** Relative Atom ids, URLs inside sanitized HTML and `xml:base` on channel, item and entry children are now resolved, so ids of already seen entries can change once. A fetched feed uses `Content-Location` or the post-redirect URL as its base, so item links can change too.
- **RSS elements.** The last `author` and `link` win, `<author>` is listed in `authors`, repeated links and tags are collapsed, and RSS 1.0 ignores unknown prefixes on `title`, `link` and `description`.
- **`bozo`.** Ill-formed XML sets it, and a JSON Feed without `version` is parsed with it. The unresolved entity and nesting depth messages changed, and field-specific reasons take precedence.
- **Sanitizer budget.** Sanitizer work and output are bounded per field; a value over the budget is returned as escaped text.

**Rust**

- URL fields are `Option<Url>` instead of `Option<String>`. `Url` derefs to `str`, so `as_deref()` still works; use `.into()` to assign a string. See [`feedparser-rs-core`](crates/feedparser-rs-core#upgrading-to-09).
- The parser no longer returns `FeedError::XmlError`.

**Python**

- Python 3.10 is no longer supported.
- `d.items` is the mapping method; use `d.entries` or `d["items"]`.
- The oversize feed error no longer states the actual size. See the [Python README](crates/feedparser-rs-py/README.md#upgrading-to-09).

The [changelog](CHANGELOG.md) lists every change, including the new `fprs` tool, pickle support and the `serde` feature.

## Character Encoding

Strings passed to the Python and Node.js bindings, and to `parse_str_with_options` in Rust, are already decoded: they are not decoded again, a declared encoding is ignored and `encoding` is `utf-8`.

For bytes, the parser picks the encoding in this order:

1. Byte order mark
2. `charset` of the HTTP `Content-Type` header (`parse_url` only; ignored for JSON bodies)
3. XML declaration at the start of the document (leading ASCII whitespace is allowed)
4. UTF-8

Unknown labels, and labels that map to the WHATWG `replacement` encoding (such as `iso-2022-kr`), are skipped.

`encoding` reports the encoding that decoded the document, as a lowercase WHATWG name: a feed declared as `iso-8859-1` reports `windows-1252`. The bytes can overrule the chosen label. The parser rejects it if:

- the label names a single-byte encoding, and the body contains non-ASCII bytes that are valid UTF-8
- the label names UTF-16, there is no BOM, and the body starts (after any ASCII whitespace) with a single-byte `<`

When the label is rejected, or decoding with it fails, the parser tries in turn:

1. UTF-8, if the body is valid UTF-8
2. The XML declaration encoding, if there is no BOM and the body decodes with it without errors (a declaration the rules above reject is not used)

If neither works, invalid sequences become U+FFFD, decoded with the chosen encoding, or with UTF-8 if the label was rejected.

Documents with a UTF-16 BOM, and genuine BOM-less UTF-16 (NUL-interleaved), are decoded as UTF-16. Documents with a UTF-32 BOM are decoded as UTF-32 and report `utf-32le` or `utf-32be`; invalid units become U+FFFD.

Decoding with a fallback or replacing a byte sets `bozo`, and `bozo_exception` describes the problem (unless the parser already recorded another one).

## Cargo Features

| Feature | Description | Default |
|---------|-------------|---------|
| `http` | Enable URL fetching with reqwest (gzip/deflate/brotli support) | Yes |
| `serde` | `Serialize`/`Deserialize` for the core result types | No |

To disable HTTP support and reduce dependencies:

```toml
[dependencies]
feedparser-rs = { version = "0.9", default-features = false }
```

## Workspace Structure

| Crate | Description | Package |
|-------|-------------|---------|
| [`feedparser-rs`](crates/feedparser-rs-core) | Core Rust parser | [crates.io](https://crates.io/crates/feedparser-rs) |
| [`feedparser-rs-cli`](crates/feedparser-rs-cli) | `fprs` command line tool | [crates.io](https://crates.io/crates/feedparser-rs-cli) |
| [`feedparser-rs-node`](crates/feedparser-rs-node) | Node.js bindings | [npm](https://www.npmjs.com/package/feedparser-rs) |
| [`feedparser-rs-py`](crates/feedparser-rs-py) | Python bindings | [PyPI](https://pypi.org/project/feedparser-rs) |

## Development

Building and linting the whole workspace needs a Python 3.11+ interpreter, because it includes the PyO3 bindings. See the [Contributing Guide](CONTRIBUTING.md) for setup, lint policy, and fuzzing.

Tasks and non-Rust tool versions are managed by [mise](https://mise.jdx.dev); Rust toolchains come from rustup.

```bash
# Install the locked tools
mise trust
mise install --locked

# Run all CI checks
mise run ci

# Run benchmarks
cargo bench -p feedparser-rs
```

See all available tasks:

```bash
mise tasks ls
```

## Benchmarks

Measured on Apple M1 Pro, parsing real-world RSS feeds:

| Feed Size | Time | Throughput |
|-----------|------|------------|
| Small (2 KB) | **10.7 us** | 187 MB/s |
| Medium (20 KB) | **93.6 us** | 214 MB/s |
| Large (200 KB) | **939 us** | 213 MB/s |

Format detection: **128 ns** (near-instant)

### vs Python feedparser

| Operation | feedparser-rs | Python feedparser | Speedup |
|-----------|---------------|-------------------|---------|
| Parse 20 KB RSS | 0.09 ms | 8.5 ms | **94x** |
| Parse 200 KB RSS | 0.94 ms | 85 ms | **90x** |

> [!TIP]
> Run your own benchmarks with `cargo bench` or time Python feedparser on the same fixtures with `mise exec -- uv run --no-project --with-requirements benchmarks/python/requirements.txt python benchmarks/python/bench_feedparser.py`.

## MSRV Policy

Minimum Supported Rust Version: **1.100.0** (edition 2024).

MSRV increases are considered breaking changes and will result in a minor version bump.

## License

Licensed under either of:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

at your option.

## Contributing

Contributions are welcome! Please read our [Contributing Guide](CONTRIBUTING.md) before submitting a pull request.

This project follows the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct).
