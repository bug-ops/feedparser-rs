# feedparser-rs

[![npm](https://img.shields.io/npm/v/feedparser-rs)](https://www.npmjs.com/package/feedparser-rs)
[![Node](https://img.shields.io/node/v/feedparser-rs)](https://www.npmjs.com/package/feedparser-rs)
[![License](https://img.shields.io/npm/l/feedparser-rs)](https://github.com/bug-ops/feedparser-rs/blob/main/LICENSE-MIT)

High-performance RSS/Atom/JSON Feed parser for Node.js, written in Rust.

Drop-in replacement for Python's `feedparser` library, offering 10-100x performance improvement.

## Features

- **Fast**: Written in Rust, 10-100x faster than Python feedparser
- **Tolerant**: Handles malformed feeds with bozo flag (like feedparser)
- **Sanitized by default**: values typed as HTML or XHTML are sanitized against XSS unless disabled via `parseWithOptions`; [`text/plain` values are returned raw](#html-sanitization-and-escaping)
- **Multi-format**: RSS 0.9x/1.0/2.0, Atom 0.3/1.0, JSON Feed 1.0/1.1
- **Entry images**: `entry.image` from `itunes:image` or the JSON Feed item `image`
- **JSON Feed extensions**: `_`-prefixed custom objects (e.g. `_cast`) captured as `feed.jsonExtensions`/`entry.jsonExtensions`; authors (`Person`), attachments (`Enclosure`) and hubs (`Link`) carry their own `jsonExtensions`, sanitized the same way
- **HTTP fetching**: Built-in URL fetching with compression support
- **TypeScript**: Full TypeScript definitions included
- **Zero-copy**: Efficient parsing with minimal allocations

## Installation

```bash
npm install feedparser-rs
# or
yarn add feedparser-rs
# or
pnpm add feedparser-rs
```

> **Important:** Requires Node.js 18 or later.

The single `feedparser-rs` package contains the native binaries for every supported platform (macOS x64 and arm64, Linux x64 and arm64 glibc, Windows x64). There are no per-platform packages and no `optionalDependencies`, so installs work with `--omit=optional`, `--no-optional` and offline mirrors.

The Linux binaries are built against glibc 2.17 and run on glibc 2.17 or later; the release workflow fails if a binary needs a newer glibc. musl-based distributions such as Alpine are not supported.

## Quick Start

```javascript
import { parse } from 'feedparser-rs';

const feed = parse(`
  <?xml version="1.0"?>
  <rss version="2.0">
    <channel>
      <title>My Blog</title>
      <item>
        <title>Hello World</title>
        <link>https://example.com/1</link>
      </item>
    </channel>
  </rss>
`);

console.log(feed.feed.title);  // "My Blog"
console.log(feed.entries[0].title);  // "Hello World"
console.log(feed.version);  // "rss20"
```

`version` is one of these for RSS: `rss090` (Netscape RDF feeds only), `rss091n`, `rss091u`, `rss092`, `rss093`, `rss094`, `rss20` (also for any `2.x`) and `rss` (a missing `version` attribute, `0.90` on `<rss>`, or any other `version` value); RSS 1.0 reports `rss10`.

## HTML Sanitization and Escaping

Values typed `text/html` or `application/xhtml+xml` are sanitized by default. RSS declares no type, so text there that only looks like markup (`Vec<Title>`, `if x<y`) is typed `text/html` and escaped rather than stripped. Relative URLs inside sanitized HTML are resolved against the value's base unless `resolveRelativeUris` is `false`. Fragment-only references such as `#fn1` stay as written.

**Important:** Values typed `text/plain` are **not** sanitized or escaped. This covers values without markup, Atom text constructs without `type`, and JSON Feed `title`, `description` (the feed subtitle) and `summary`. Escape them before you render them as HTML:

```javascript
import { parse } from 'feedparser-rs';

const escapeHtml = (s) =>
  s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

const { feed } = parse(
  '<feed xmlns="http://www.w3.org/2005/Atom"><title>&lt;script&gt;x&lt;/script&gt;</title></feed>'
);
const { type, value } = feed.titleDetail;
const isHtml = type === 'text/html' || type === 'application/xhtml+xml';
const safe = isHtml ? value : escapeHtml(value);
```

Also escape strings that have no `*Detail` companion, such as author names and tags. With `sanitizeHtml: false`, treat every value as untrusted.

HTML that is too expensive to sanitize is returned as escaped text.

**URL schemes:** `javascript:`, `data:` and other unacceptable schemes are blanked in every URL field, even with `sanitizeHtml: false`. `tel:` is allowed.

## HTTP Fetching

Fetch and parse feeds directly from URLs:

```javascript
import { parseUrl } from 'feedparser-rs';

const feed = await parseUrl('https://example.com/feed.xml');
console.log(feed.feed.title);
console.log(`Fetched ${feed.entries.length} entries`);

// Subsequent fetch with conditional GET (uses ETag/Last-Modified)
const feed2 = await parseUrl('https://example.com/feed.xml', feed.etag, feed.modified);
if (feed2.status === 304) {
  console.log('Not modified, use cached version');
}
```

**Note:** `parseUrl` returns a `Promise`. The request runs on the libuv thread pool (default size 4, shared with `fs` and `dns`), so the event loop stays free while it is in flight. Four slow fetches in parallel occupy the whole pool and delay other `fs` and `dns` work; raise `UV_THREADPOOL_SIZE` before the process starts if you fetch many feeds concurrently.

> **Tip:** `parseUrl` automatically handles compression (gzip, deflate, brotli) and follows redirects.

The decompressed response body is capped at 100 MB, or at `limits.maxFeedSizeBytes` with `parseUrlWithOptions`. A larger body rejects the Promise.

### Parsing from Buffer

```javascript
import { parse } from 'feedparser-rs';

const response = await fetch('https://example.com/feed.xml');
const buffer = Buffer.from(await response.arrayBuffer());
const feed = parse(buffer);
```

## API

### `parse(source: Buffer | string): ParsedFeed`

Parse a feed from bytes or string.

**Parameters:**
- `source` - Feed content as Buffer or string. A string is not decoded again: a declared encoding is ignored and `encoding` is `utf-8`

**Returns:**
- `ParsedFeed` object with feed metadata and entries

**Throws:**
- `Error` if the input exceeds the size limit or parsing fails catastrophically

### `parseWithOptions(source: Buffer | string, options?: ParseOptions): ParsedFeed`

Like `parse`, with full control over parsing behavior via a `ParseOptions` object:

```typescript
interface ParseOptions {
  limits?: ParserLimits;        // Resource limits; omitted fields keep the defaults
  sanitizeHtml?: boolean;       // Sanitize HTML-bearing fields (default: true)
  resolveRelativeUris?: boolean; // Resolve relative URLs against the feed's base URL (default: true)
}
```

```javascript
const feed = parseWithOptions(xml, {
  limits: { maxFeedSizeBytes: 10_485_760, maxEntries: 500 },
  sanitizeHtml: false,
});
```

`ParserLimits` has one optional numeric field per limit, in camelCase: `maxEntries`, `maxFeedSizeBytes`, `maxTextLength`, `maxNestingDepth`, `maxLinksPerEntry`, and the per-collection and podcast limits. The complete list with defaults is in the generated [`index.d.ts`](index.d.ts). Each value must be an integer between 0 and 2^53-1; anything else throws an error with code `InvalidArg` that names the field.

**Note:** `maxSize` was removed. Passing it throws `InvalidArg` instead of silently ignoring the cap. Use `limits.maxFeedSizeBytes`.

> **Important:** All fields are optional and independently overridable; omitted fields keep
> their default. `sanitizeHtml` defaults to `true` — disable it only for feed sources you fully
> trust.

### `parseUrl(url: string, etag?: string, modified?: string, userAgent?: string): Promise<ParsedFeed>`

Fetch and parse a feed from an HTTP/HTTPS URL, with conditional GET support. Returns a `Promise` that resolves when the request completes; the request runs on the libuv thread pool.

**Parameters:**
- `url` - Feed URL to fetch
- `etag` - ETag from a previous fetch, for conditional GET
- `modified` - Last-Modified value from a previous fetch, for conditional GET
- `userAgent` - Custom `User-Agent` header

**Returns:**
- A `Promise` of a `ParsedFeed` object with HTTP metadata (`status`, `href`, `etag`, `modified`, `headers`) populated. On a `304 Not Modified` response, `entries` is empty and `status` is `304`.

> **Note:** Only available when the `http` Cargo feature is enabled (the default for the published npm package).

### `parseUrlWithOptions(url: string, etag?: string, modified?: string, userAgent?: string, options?: ParseOptions): Promise<ParsedFeed>`

Like `parseUrl`, with full control over parsing behavior via the same `ParseOptions` object as
`parseWithOptions` above (`limits`, `sanitizeHtml`, `resolveRelativeUris`). An invalid `limits` value rejects the Promise with code `InvalidArg`.

### `detectFormat(source: Buffer | string): string`

Detect feed format without full parsing.

**Returns:**
- Format string: `"rss20"`, `"atom10"`, `"json11"`, etc.

```javascript
const format = detectFormat('<feed xmlns="http://www.w3.org/2005/Atom">...</feed>');
console.log(format);  // "atom10"
```

## Types

> **Note:** Field names follow napi-rs's automatic snake_case → camelCase conversion. Fields below are a representative subset — see `index.d.ts` for the complete definitions, including `Link`, `Person`, `Tag`, `Image`, `Enclosure`, `Itunes*`, `Podcast*`, `Media*`, and Dublin Core/GeoRSS fields.

### ParsedFeed

```typescript
interface ParsedFeed {
  feed: FeedMeta;
  entries: Entry[];
  bozo: boolean;
  bozoException?: string;
  encoding: string;
  version: string;
  namespaces: Record<string, string>;
  status?: number;                   // HTTP status code (parseUrl only)
  href?: string;                      // Final URL after redirects (parseUrl only)
  etag?: string;                      // For conditional GET (parseUrl only)
  modified?: string;                  // Last-Modified header (parseUrl only)
  headers?: Record<string, string>;   // Full response headers (parseUrl only)
}
```

### FeedMeta

Dates are exposed as a raw string (original value, timezone preserved) plus a `*Parsed`
variant with milliseconds since epoch.

```typescript
interface FeedMeta {
  title?: string;
  titleDetail?: TextConstruct;
  link?: string;
  links: Link[];
  subtitle?: string;
  updated?: string;          // Raw date string
  updatedParsed?: number;    // Milliseconds since epoch
  published?: string;
  publishedParsed?: number;
  author?: string;
  authors: Person[];
  language?: string;
  image?: Image;
  tags: Tag[];
  id?: string;
  ttl?: string;               // Kept as string for feedparser compatibility
  itunes?: ItunesFeedMeta;
  podcast?: PodcastMeta;
  jsonExtensions: Record<string, unknown>;  // JSON Feed `_`-prefixed custom objects; empty for RSS/Atom
  // ...and more: subtitleDetail, summary, contributors, publisher, rights,
  // generator, icon, logo, syndication, media*, cloud, textinput, etc.
}
```

### Entry

```typescript
interface Entry {
  id?: string;
  title?: string;
  link?: string;
  links: Link[];
  summary?: string;
  content: Content[];
  published?: string;         // Raw date string
  publishedParsed?: number;   // Milliseconds since epoch
  updated?: string;
  updatedParsed?: number;
  author?: string;
  authors: Person[];
  tags: Tag[];
  enclosures: Enclosure[];
  mediaTitle?: string;
  image?: Image;              // Entry image: itunes:image href or JSON Feed item `image`
  itunes?: ItunesEntryMeta;   // Episode duration, explicit, image, episode/season number
  podcast?: PodcastEntryMeta; // Podcast 2.0: transcripts, chapters, soundbites, persons
  jsonExtensions: Record<string, unknown>;  // JSON Feed `_`-prefixed custom objects; empty for RSS/Atom
  // ...and more: titleDetail, subtitleDetail, rights, created*, expired*,
  // publisher, contributors, comments, source, media*, thr*, dc*, etc.
}
```

> **Note:** See `index.d.ts` for complete type definitions.

## Error Handling

The library uses a "bozo" flag (like feedparser) to indicate parsing errors while still returning partial results:

```javascript
const feed = parse('<rss><channel><title>Broken</title></rss>');

if (feed.bozo) {
  console.warn('Feed has errors:', feed.bozoException);
}

// Still can access parsed data
console.log(feed.feed.title);  // "Broken"
```

### Thrown Errors

Some operations throw errors for catastrophic failures (e.g., input exceeding size limits, network errors):

```javascript
try {
  const feed = parseWithOptions(largeXml, { limits: { maxFeedSizeBytes: 10 } });
} catch (err) {
  // err.code indicates the error category:
  // 'InvalidArg' = bad input (XML/JSON parse error, invalid URL, encoding error)
  // 'GenericFailure' = I/O or network error (file/socket error, HTTP failure)
  if (err.code === 'InvalidArg') {
    console.error('Invalid input:', err.message);
  } else if (err.code === 'GenericFailure') {
    console.error('I/O or network error:', err.message);
  }
}
```

#### Fetch failures

`parseUrl` and `parseUrlWithOptions` reject with an `Error` whose `name` is `FetchError`. Its `code` names the cause:

| `code` | Cause | Extra properties |
|--------|-------|------------------|
| `ERR_HTTP_STATUS` | 4xx or 5xx response | `status`, `url` |
| `ERR_BLOCKED_ADDRESS` | URL, redirect or resolved address rejected by SSRF protection | |
| `ERR_TOO_MANY_REDIRECTS` | Redirect limit exceeded | |
| `ERR_BODY_TOO_LARGE` | Body exceeded the size limit | `limit` (bytes) |
| `ERR_INVALID_HEADER` | Invalid request header value | |
| `ERR_INVALID_URL` | URL could not be parsed | |
| `ERR_TRANSPORT` | Connection, TLS or timeout failure | `isTimeout` |

```javascript
try {
  await parseUrl('https://example.com/feed.xml');
} catch (err) {
  if (err.name === 'FetchError' && err.code === 'ERR_HTTP_STATUS') {
    console.error(`Server answered ${err.status} for ${err.url}`);
  } else {
    throw err;
  }
}
```

Other rejections, such as a parse failure or an invalid `limits` value, keep the `InvalidArg` and `GenericFailure` codes above.

**Note:** The thrown `Error` object's `.code` property is a string (`'InvalidArg'` | `'GenericFailure'`). Use it to distinguish input validation errors from transient I/O failures when deciding whether to retry.

## Character Encoding

For `Buffer` input and URL fetches, the parser picks the encoding in this order:

1. Byte order mark
2. `charset` of the HTTP `Content-Type` header (`parseUrl` only; ignored for JSON bodies)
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

Decoding with a fallback or replacing a byte sets `bozo`, and `bozoException` describes the problem (unless the parser already recorded another one).

## Dates

Each date field is exposed twice: the raw string as it appeared in the feed (timezone
preserved) and a `*Parsed` variant with milliseconds since Unix epoch, ready for `Date`:

```javascript
const entry = feed.entries[0];
console.log(entry.published);        // e.g. "Mon, 06 Jul 2026 10:00:00 -0800" (raw string)
if (entry.publishedParsed) {
  const date = new Date(entry.publishedParsed);
  console.log(date.toISOString());
}
```

## Upgrading to 0.9

0.9 is a breaking release. Changes that may need code edits:

- Plain values are typed `text/plain` and returned unescaped. [Escape them](#html-sanitization-and-escaping) before rendering.
- RSS text that only looks like markup is escaped instead of stripped.
- `javascript:`, `data:` and other unacceptable URL schemes are blanked, and a blanked link or enclosure is not stored.
- Relative Atom `id` values are resolved against the document base, so ids of already seen entries can change once.
- Relative URLs inside sanitized HTML are resolved unless `resolveRelativeUris` is `false`.
- In RSS the last `author` and `link` win, and repeated links and tags are collapsed.
- Ill-formed XML and a JSON Feed without `version` set `bozo`; some `bozoException` messages changed.

See the [changelog](https://github.com/bug-ops/feedparser-rs/blob/main/CHANGELOG.md) for every change.

## Performance

Benchmarks on Apple M1 Pro:

| Feed Size | Time | Throughput |
|-----------|------|------------|
| Small (2 KB) | 0.01 ms | 187 MB/s |
| Medium (20 KB) | 0.09 ms | 214 MB/s |
| Large (200 KB) | 0.94 ms | 213 MB/s |

### vs Python feedparser

| Operation | feedparser-rs | Python feedparser | Speedup |
|-----------|---------------|-------------------|---------|
| Parse 20 KB RSS | 0.09 ms | 8.5 ms | **94x** |
| Parse 200 KB RSS | 0.94 ms | 85 ms | **90x** |

> **Tip:** For best performance, pass `Buffer` instead of `string` to avoid UTF-8 conversion overhead.

## Platform Support

Pre-built binaries for all of these platforms ship inside the one npm package:

| Platform | Architecture |
|----------|--------------|
| macOS | Intel (x64), Apple Silicon (arm64) |
| Linux | x64, arm64 |
| Windows | x64 |

Minimum Node.js version: 18 (per `package.json` `engines`). CI tests run on Node.js 22 and 24.

## Development

The tasks use [mise](https://mise.jdx.dev) for the locked Node.js and pnpm versions and need a Rust toolchain from [rustup](https://rustup.rs). See the [Contributing Guide](../../CONTRIBUTING.md) for setup.

```bash
# Install the locked tools
mise trust
mise install --locked

# Install locked dependencies and build the native module
mise run build:node

# Build and run tests
mise run test:node

# Build and run tests with coverage
mise run coverage:node
```

## License

Licensed under either of:

- [Apache License, Version 2.0](../../LICENSE-APACHE)
- [MIT License](../../LICENSE-MIT)

at your option.

## Links

- [GitHub](https://github.com/bug-ops/feedparser-rs)
- [npm](https://www.npmjs.com/package/feedparser-rs)
- [Rust API Documentation](https://docs.rs/feedparser-rs)
- [Changelog](../../CHANGELOG.md)
