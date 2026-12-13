# feedparser-rs

[![PyPI](https://img.shields.io/pypi/v/feedparser-rs)](https://pypi.org/project/feedparser-rs/)
[![Python](https://img.shields.io/pypi/pyversions/feedparser-rs)](https://pypi.org/project/feedparser-rs/)
[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue)](LICENSE-MIT)

High-performance RSS/Atom/JSON Feed parser for Python with feedparser-compatible API.

## Features

- **Fast**: Native Rust implementation via PyO3
- **HTTP fetching**: Built-in URL fetching with compression (gzip, deflate, brotli)
- **Conditional GET**: ETag/Last-Modified support for efficient polling
- **Tolerant parsing**: Bozo flag for graceful handling of malformed feeds
- **Sanitized by default**: HTML-bearing fields are sanitized against XSS unless explicitly disabled via `sanitize_html=False`
- **Multi-format**: RSS 0.9x/1.0/2.0, Atom 0.3/1.0, JSON Feed 1.0/1.1
- **Podcast support**: iTunes and Podcast 2.0 namespace extensions (Podcast 2.0 in RSS 2.0, RSS 1.0 and Atom)
- **Entry images**: `entry.image` from `itunes:image` or the JSON Feed item `image`
- **JSON Feed extensions**: `_`-prefixed custom objects (e.g. `_cast`) captured as `feed.json_extensions`/`entry.json_extensions` dicts; authors, attachments (enclosures) and hubs (links) carry their own `json_extensions`, sanitized the same way, and `keys()` of these types always lists `json_extensions`
- **feedparser-compatible**: Dict-style access, field aliases, same API patterns
- **DoS protection**: Built-in resource limits

## Installation

```bash
pip install feedparser-rs
```

> **Important:** Requires Python 3.11 or later.

## Usage

### Basic Parsing

```python
import feedparser_rs

# Parse from string, bytes, or URL (auto-detected)
d = feedparser_rs.parse("<rss>...</rss>")
d = feedparser_rs.parse(b"<rss>...</rss>")
d = feedparser_rs.parse("https://example.com/feed.xml")  # URL auto-detected

# Attribute-style access (feedparser-compatible)
print(d.feed.title)
print(d.version)  # "rss20", "atom10", etc.
print(d.bozo)  # True if parsing errors occurred

# Dict-style access (feedparser-compatible)
print(d["feed"]["title"])
print(d["entries"][0]["link"])

for entry in d.entries:
    print(entry.title)
    print(entry.published_parsed)  # time.struct_time
```

`d.version` is one of these for RSS: `rss090` (Netscape RDF feeds only), `rss091n`, `rss091u`, `rss092`, `rss093`, `rss094`, `rss20` (also for any `2.x`) and `rss` (a missing `version` attribute, `0.90` on `<rss>`, or any other `version` value); RSS 1.0 reports `rss10`.

A `str` is already decoded, so it is not decoded again: a declared encoding is ignored and `d.encoding` is `utf-8`. A `str` with lone surrogates raises `UnicodeEncodeError`.

> **Note:** Date fields like `published_parsed` return `time.struct_time` for feedparser compatibility.

**Note:** The `published`, `updated` and `created` strings hold the raw value from the feed. `expired`, `dc_date` and `thr_updated` are normalized to RFC 3339 in UTC. `entry["created"]` and `entry.get("created")` return the same string as `entry.created`, including dates that cannot be parsed. Use `created_parsed` for the parsed value.

### Fetching from URL

```python
import feedparser_rs

# Option 1: Auto-detection (recommended)
d = feedparser_rs.parse("https://example.com/feed.xml")

# Option 2: Explicit URL function
d = feedparser_rs.parse_url("https://example.com/feed.xml")

# With conditional GET for efficient polling
d = feedparser_rs.parse("https://example.com/feed.xml", etag=cached_etag, modified=cached_modified)
if d.status == 304:
    print("Feed not modified")

# With custom limits
limits = feedparser_rs.ParserLimits(max_entries=100)
d = feedparser_rs.parse_with_limits("https://example.com/feed.xml", limits=limits)
```

> **Tip:** URL fetching supports automatic compression (gzip, deflate, brotli) and follows redirects.

The decompressed response body is capped at 100 MB, or at `max_feed_size_bytes` of the limits you pass. A larger body raises `BodyTooLargeError`.

The GIL is released while a feed is fetched and parsed, so other Python threads keep running. Use a `ThreadPoolExecutor` to fetch several feeds in parallel.

#### Handling fetch failures

Every failed fetch raises a subclass of `FetchError`, which itself subclasses `RuntimeError`, so existing `except RuntimeError` handlers keep working:

```python
import feedparser_rs

try:
    d = feedparser_rs.parse_url("https://example.com/feed.xml")
except feedparser_rs.HTTPStatusError as e:
    print(f"Server answered {e.status} for {e.url}")
except feedparser_rs.BodyTooLargeError as e:
    print(f"Body exceeds {e.limit} bytes")
except feedparser_rs.TransportError as e:
    print("Timed out" if e.is_timeout else "Connection failed")
except feedparser_rs.FetchError as e:
    print(f"Fetch failed: {e}")
```

| Exception | Cause | Extra attributes |
|-----------|-------|------------------|
| `FetchError` | Base class; `status` and `url` are `None` unless the server answered with a failure status | `status`, `url` |
| `HTTPStatusError` | 4xx or 5xx response | `status`, `url` |
| `BlockedAddressError` | URL, redirect or resolved address rejected by SSRF protection | |
| `TooManyRedirectsError` | Redirect limit exceeded | |
| `BodyTooLargeError` | Body exceeded the size limit | `limit` (bytes) |
| `InvalidHeaderError` | Invalid request header value | |
| `InvalidURLError` | URL could not be parsed | |
| `TransportError` | Connection, TLS or timeout failure | `is_timeout` |

### Character Encoding

For `bytes` input and URL fetches, the parser picks the encoding in this order:

1. Byte order mark
2. `charset` of the HTTP `Content-Type` header (URL fetches only; ignored for JSON bodies)
3. XML declaration at the start of the document (leading ASCII whitespace is allowed)
4. UTF-8

Unknown labels, and labels that map to the WHATWG `replacement` encoding (such as `iso-2022-kr`), are skipped.

`d.encoding` reports the encoding that decoded the document, as a lowercase WHATWG name: a feed declared as `iso-8859-1` reports `windows-1252`. The bytes can overrule the chosen label. The parser rejects it if:

- the label names a single-byte encoding, and the body contains non-ASCII bytes that are valid UTF-8
- the label names UTF-16, there is no BOM, and the body starts (after any ASCII whitespace) with a single-byte `<`

When the label is rejected, or decoding with it fails, the parser tries in turn:

1. UTF-8, if the body is valid UTF-8
2. The XML declaration encoding, if there is no BOM and the body decodes with it without errors (a declaration the rules above reject is not used)

If neither works, invalid sequences become U+FFFD, decoded with the chosen encoding, or with UTF-8 if the label was rejected.

Documents with a UTF-16 BOM, and genuine BOM-less UTF-16 (NUL-interleaved), are decoded as UTF-16. Documents with a UTF-32 BOM are decoded as UTF-32 and report `utf-32le` or `utf-32be`; invalid units become U+FFFD.

Decoding with a fallback or replacing a byte sets `d.bozo`, and `d.bozo_exception` describes the problem (unless the parser already recorded another one).

### HTML Sanitization

HTML-bearing fields (titles, summaries, `content:encoded`, etc.) are sanitized by default to
strip dangerous markup, matching feedparser's sanitizer coverage:

```python
import feedparser_rs

# Default: sanitize_html=True, resolve_relative_uris=True
d = feedparser_rs.parse(feed_data)

# Trust this feed source; skip the sanitizer pass
d = feedparser_rs.parse(feed_data, sanitize_html=False)
```

> **Important:** Disabling `sanitize_html` is **not recommended** unless you fully trust the feed
> source and have other security measures in place.

## Migration from feedparser

feedparser-rs is designed as a drop-in replacement for Python feedparser:

```python
# Drop-in replacement
import feedparser_rs as feedparser

# Same API patterns work
d = feedparser.parse("https://example.com/feed.xml")
print(d.feed.title)
print(d["feed"]["title"])  # Dict-style access works too
print(d.entries[0].link)

# Deprecated field names supported
print(d.feed.description)  # → d.feed.subtitle
print(d.channel.title)  # → d.feed.title
print(d.items[0].guid)  # → d.entries[0].id
```

### Supported Field Aliases

| Old Name | Maps To |
|----------|---------|
| `feed.description` | `feed.subtitle` or `feed.summary` |
| `feed.tagline` | `feed.subtitle` |
| `feed.copyright` | `feed.rights` |
| `feed.modified` | `feed.updated` |
| `channel` | `feed` |
| `items` | `entries` |
| `entry.guid` | `entry.id` |
| `entry.description` | `entry.summary` |
| `entry.issued` | `entry.published` |

## Upgrading to 0.8

- `ParserLimits` takes keyword-only arguments (`ParserLimits(100)` raises `TypeError`) and covers every core limit. Its default `max_feed_size_bytes` is 104857600.
- Fetch failures raise `FetchError` subclasses. They are still `RuntimeError`s, so existing `except RuntimeError` handlers keep working.
- `entry["created"]` and `entry.get("created")` return the raw feed date string, like `entry.created`. Unparseable dates return the raw string instead of `None`.
- `keys()`, `values()`, `items()` and `in` of `Person`, `Link` and `Enclosure` always include `json_extensions`.
- A `str` containing lone surrogates raises `UnicodeEncodeError` instead of `TypeError`.
- Input over `max_feed_size_bytes` raises before parsing.

See the [changelog](https://github.com/bug-ops/feedparser-rs/blob/main/CHANGELOG.md) for every change.

## Advanced Usage

### Custom Resource Limits

```python
import feedparser_rs

limits = feedparser_rs.ParserLimits(
    max_feed_size_bytes=50_000_000,  # 50 MB
    max_entries=5_000,
    max_authors=20,
    max_links_per_entry=50,
)

d = feedparser_rs.parse_with_limits(feed_data, limits=limits)
```

`ParserLimits` takes keyword arguments only: `ParserLimits(100)` raises `TypeError`. Omitted limits keep the defaults, and each limit is readable as an attribute (`limits.max_entries`). Two presets cover common cases:

```python
untrusted = feedparser_rs.ParserLimits.strict()  # for untrusted feeds
trusted = feedparser_rs.ParserLimits.permissive()  # for trusted, very large feeds
```

Input larger than `max_feed_size_bytes` raises `ValueError` before parsing. Most collections, such as links, authors and tags, are truncated at a count limit, in XML and JSON Feed alike.

### Format Detection

```python
import feedparser_rs

version = feedparser_rs.detect_format(feed_data)
print(version)  # "rss20", "atom10", "json11", etc.
```

### Podcast Support

```python
import feedparser_rs

d = feedparser_rs.parse(podcast_feed)

# iTunes metadata
if d.feed.itunes:
    print(d.feed.itunes.author)
    print(d.feed.itunes.categories)

# Episode metadata
for entry in d.entries:
    if entry.itunes:
        print(f"Duration: {entry.itunes.duration}")  # e.g. "01:30:00"

    # Podcast 2.0: episode-level value split, chat rooms, etc.
    if entry.podcast and entry.podcast.value:
        print(f"Time splits: {len(entry.podcast.value.time_splits)}")
```

## API Reference

### Functions

- `parse(source, etag=None, modified=None, user_agent=None, sanitize_html=True, resolve_relative_uris=True)` — Parse feed from bytes, str, or URL (auto-detected)
- `parse_url(url, etag=None, modified=None, user_agent=None, sanitize_html=True, resolve_relative_uris=True)` — Fetch and parse feed from URL
- `parse_with_limits(source, etag=None, modified=None, user_agent=None, limits=None, sanitize_html=True, resolve_relative_uris=True)` — Parse with custom resource limits
- `parse_url_with_limits(url, etag=None, modified=None, user_agent=None, limits=None, sanitize_html=True, resolve_relative_uris=True)` — Fetch and parse with custom limits
- `detect_format(source)` — Detect feed format without full parsing

### Classes

- `FeedParserDict` — Parsed feed result (supports both attribute and dict-style access)
  - `.feed` / `['feed']` — Feed metadata
  - `.entries` / `['entries']` — List of entries
  - `.bozo` — True if parsing errors occurred
  - `.version` — Feed version string
  - `.encoding` — Character encoding
  - `.status` — HTTP status code (for URL fetches)
  - `.etag` — ETag header (for conditional GET)
  - `.modified` — Last-Modified header (for conditional GET)

- `ParserLimits` — Resource limits; keyword-only constructor, `ParserLimits.strict()` and `ParserLimits.permissive()` presets, read-only attribute per limit
- `FetchError` — Base class of fetch failures (a `RuntimeError`); subclasses `HTTPStatusError`, `BlockedAddressError`, `TooManyRedirectsError`, `BodyTooLargeError`, `InvalidHeaderError`, `InvalidURLError`, `TransportError`

## Performance

Benchmarks vs Python feedparser on Apple M1 Pro:

| Operation | feedparser-rs | Python feedparser | Speedup |
|-----------|---------------|-------------------|---------|
| Parse 2 KB RSS | 0.01 ms | 0.9 ms | **90x** |
| Parse 20 KB RSS | 0.09 ms | 8.5 ms | **94x** |
| Parse 200 KB RSS | 0.94 ms | 85 ms | **90x** |

> **Tip:** For maximum performance, pass `bytes` instead of `str` to avoid UTF-8 re-encoding.

## Platform Support

Pre-built wheels available for:

| Platform | Architecture |
|----------|--------------|
| macOS | Intel (x64), Apple Silicon (arm64) |
| Linux | x64, arm64 |
| Windows | x64 |

Supported Python versions: 3.11, 3.12, 3.13, 3.14, 3.15

Each platform has one stable ABI (`abi3`) wheel, tagged `cp311-abi3`, that serves all of these versions.

## Development

```bash
git clone https://github.com/bug-ops/feedparser-rs
cd feedparser-rs/crates/feedparser-rs-py
pip install maturin
maturin develop
```

## License

Licensed under either of:

- [Apache License, Version 2.0](../../LICENSE-APACHE)
- [MIT License](../../LICENSE-MIT)

at your option.

## Links

- [GitHub](https://github.com/bug-ops/feedparser-rs)
- [PyPI](https://pypi.org/project/feedparser-rs/)
- [Rust API Documentation](https://docs.rs/feedparser-rs)
- [Changelog](../../CHANGELOG.md)
