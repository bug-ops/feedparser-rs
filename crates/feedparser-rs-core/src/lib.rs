// Regression guard for issue #456/#460: parser helpers were refactored to keep
// every function under clippy's default 7-argument threshold via XmlCtx/EntryCtx/*Ctx
// context structs. `forbid` (not `deny`) so a future `#[allow(clippy::too_many_arguments)]`
// can't silently opt back out. A crate-level attribute (not a Cargo.toml lints table
// entry) so `[lints] workspace = true` keeps inheriting the full workspace rust+clippy
// lint sets unmodified — this crate has no proc-macro-generated `#[allow(clippy::all)]`
// (unlike feedparser-rs-node's `#[napi]`), so `forbid` is safe here.
#![forbid(clippy::too_many_arguments)]
#![forbid(unsafe_code)]
// Public API growth guard (#637): a public struct with all-public fields or a public enum
// must be `#[non_exhaustive]`, or carry an `#[expect]` explaining why it is deliberately closed.
#![warn(clippy::exhaustive_structs, clippy::exhaustive_enums)]

//! # feedparser-rs: High-performance RSS/Atom/JSON Feed parser
//!
//! A pure Rust implementation of feed parsing with API compatibility for Python's
//! [feedparser](https://github.com/kurtmckee/feedparser) library. Designed for
//! 10-100x faster feed parsing with identical behavior.
//!
//! ## Quick Start
//!
//! ```
//! use feedparser_rs::parse;
//!
//! let xml = r#"
//!     <?xml version="1.0"?>
//!     <rss version="2.0">
//!         <channel>
//!             <title>Example Feed</title>
//!             <link>https://example.com</link>
//!             <item>
//!                 <title>First Post</title>
//!                 <link>https://example.com/post/1</link>
//!             </item>
//!         </channel>
//!     </rss>
//! "#;
//!
//! let feed = parse(xml.as_bytes()).unwrap();
//! assert!(!feed.bozo);
//! assert_eq!(feed.feed.title.as_deref(), Some("Example Feed"));
//! assert_eq!(feed.entries.len(), 1);
//! ```
//!
//! ## Supported Formats
//!
//! | Format | Versions | Detection |
//! |--------|----------|-----------|
//! | RSS | 0.91 - 0.94, 2.x | `<rss>` element |
//! | RSS 1.0, 0.90 | RDF-based | `<rdf:RDF>` root |
//! | Atom | 0.3, 1.0 | `<feed>` with Atom namespace |
//! | JSON Feed | 1.0, 1.1 | `version` field equal to `https://jsonfeed.org/version/1` or `https://jsonfeed.org/version/1.1` |
//!
//! ## Namespace Extensions
//!
//! The parser supports common feed extensions:
//!
//! - **iTunes/Podcast** (`itunes:`) - Podcast metadata, categories, explicit flags
//! - **Podcast 2.0** (`podcast:`) - Transcripts, chapters, funding, persons
//! - **Dublin Core** (`dc:`) - Creator, date, rights, subject
//! - **Media RSS** (`media:`) - Thumbnails, content, descriptions
//! - **Content** (`content:encoded`) - Full HTML content
//! - **Syndication** (`sy:`) - Update frequency hints
//! - **`GeoRSS`** (`georss:`) - Geographic coordinates
//! - **Creative Commons** (`cc:`, `creativeCommons:`) - License information
//!
//! ## Type-Safe URL and MIME Handling
//!
//! The library uses semantic newtypes for improved type safety:
//!
//! ```
//! use feedparser_rs::{Url, MimeType, Email};
//!
//! // Url - a URL string; one with a scheme such as `javascript:` is stored empty
//! let url = Url::new("https://example.com/feed.xml");
//! assert_eq!(url.as_str(), "https://example.com/feed.xml");
//! assert!(url.starts_with("https://")); // Deref to str
//!
//! // MimeType - uses Arc<str> for efficient cloning
//! let mime = MimeType::new("application/rss+xml");
//! let clone = mime.clone(); // Cheap: just increments refcount
//!
//! // Email - wraps email addresses
//! let email = Email::new("author@example.com");
//! ```
//!
//! These types implement <code>[`Deref`](std::ops::Deref)&lt;Target=str&gt;</code>, so string methods work directly:
//!
//! ```
//! use feedparser_rs::Url;
//!
//! let url = Url::new("https://example.com/path?query=1");
//! assert!(url.contains("example.com"));
//! assert_eq!(url.len(), 32);
//! ```
//!
//! ## The Bozo Pattern
//!
//! Following Python feedparser's philosophy, this library **never panics** on
//! malformed input. Instead, it sets the `bozo` flag and continues parsing:
//!
//! ```
//! use feedparser_rs::parse;
//!
//! // XML with undefined entity - triggers bozo
//! let xml_with_entity = b"<rss version='2.0'><channel><title>Test &#xFFFF;</title></channel></rss>";
//!
//! let feed = parse(xml_with_entity).unwrap();
//! // Parser handles invalid characters gracefully
//! assert!(feed.feed.title.is_some());
//! ```
//!
//! The bozo flag indicates the feed had issues but was still parseable.
//!
//! ## Resource Limits
//!
//! Protect against malicious feeds with [`ParserLimits`]:
//!
//! ```
//! use feedparser_rs::{parse_with_limits, ParserLimits};
//!
//! // Customize limits for untrusted input
//! let limits = ParserLimits::default()
//!     .with_max_entries(100)
//!     .with_max_text_length(50_000);
//!
//! let xml = b"<rss version='2.0'><channel><title>Safe</title></channel></rss>";
//! let feed = parse_with_limits(xml, limits).unwrap();
//! ```
//!
//! ## HTTP Fetching
//!
//! With the `http` feature (enabled by default), fetch feeds from URLs:
//!
//! ```no_run
//! # #[cfg(feature = "http")]
//! # {
//! use feedparser_rs::parse_url;
//!
//! // Simple fetch
//! let feed = parse_url("https://example.com/feed.xml", None, None, None)?;
//!
//! // With conditional GET for caching
//! let feed2 = parse_url(
//!     "https://example.com/feed.xml",
//!     feed.etag.as_deref(),      // ETag from previous fetch
//!     feed.modified.as_deref(),  // Last-Modified from previous fetch
//!     Some("MyApp/1.0"),         // Custom User-Agent
//! )?;
//!
//! if feed2.status == Some(304) {
//!     println!("Feed not modified since last fetch");
//! }
//! # }
//! # Ok::<(), feedparser_rs::FeedError>(())
//! ```
//!
//! ## Core Types
//!
//! - [`ParsedFeed`] - Complete parsed feed with metadata and entries
//! - [`FeedMeta`] - Feed-level metadata (title, link, author, etc.)
//! - [`Entry`] - Individual feed entry/item
//! - [`Link`], [`Person`], [`Tag`] - Common feed elements
//! - [`Url`], [`MimeType`], [`Email`] - Type-safe string wrappers
//!
//! ## Module Structure
//!
//! - [`types`] - All data structures for parsed feeds
//! - [`namespace`] - Handlers for namespace extensions (iTunes, Podcast 2.0, etc.)
//! - [`util`] - Helper functions for dates, HTML sanitization, encoding
//! - [`compat`] - Python feedparser API compatibility layer
//! - [`http`] - HTTP client for fetching feeds (requires `http` feature)

#[cfg(all(test, feature = "http"))]
mod acceptance_760;
#[cfg(all(test, feature = "http"))]
mod acceptance_760_holdout;
/// Compatibility utilities for Python feedparser API
pub mod compat;
mod error;
#[cfg(feature = "http")]
/// HTTP client module for fetching feeds from URLs
pub mod http;
mod limits;
/// Namespace handlers for extended feed formats
pub mod namespace;
mod options;
mod parser;
#[cfg(test)]
mod test_oracle;

/// Type definitions for feed data structures
///
/// This module contains all the data types used to represent parsed feeds,
/// including the main `ParsedFeed` struct and related types.
pub mod types;

/// Utility functions for feed parsing
///
/// This module provides helper functions for date parsing, HTML sanitization,
/// and encoding detection that are useful for feed processing.
pub mod util;

#[cfg(feature = "http")]
pub use error::UrlParseError;
pub use error::{FeedError, Result, XmlParseError};
pub use limits::{LimitError, ParserLimits};
pub use options::ParseOptions;
pub use parser::{
    detect_format, parse, parse_str_with_options, parse_with_limits, parse_with_options,
};
pub use types::{
    Cloud, Content, Email, Enclosure, Entry, FeedMeta, FeedVersion, Generator, Image, InReplyTo,
    ItunesCategory, ItunesEntryMeta, ItunesFeedMeta, ItunesOwner, LimitedCollectionExt, Link,
    MediaContent, MediaCopyright, MediaCredit, MediaRating, MediaThumbnail, MimeType, ParsedFeed,
    Person, PodcastChapters, PodcastChat, PodcastEntryMeta, PodcastFunding, PodcastMeta,
    PodcastPerson, PodcastSoundbite, PodcastTranscript, PodcastValue, PodcastValueRecipient,
    PodcastValueTimeSplit, Source, Tag, TextConstruct, TextInput, TextType, Url, parse_explicit,
};

pub use namespace::syndication::{SyndicationMeta, UpdatePeriod};

#[cfg(feature = "http")]
use util::base_url::BaseUrlContext;

#[cfg(feature = "http")]
pub use http::{FeedHttpClient, FeedHttpResponse};
#[cfg(feature = "http")]
pub use util::ssrf::SsrfRejection;

/// Parse feed from HTTP/HTTPS URL
///
/// Fetches the feed from the given URL and parses it. Supports conditional GET
/// using `ETag` and `Last-Modified` headers for bandwidth-efficient caching.
///
/// # Arguments
///
/// * `url` - HTTP or HTTPS URL to fetch
/// * `etag` - Optional `ETag` from previous fetch for conditional GET
/// * `modified` - Optional `Last-Modified` timestamp from previous fetch
/// * `user_agent` - Optional custom User-Agent header
///
/// # Returns
///
/// Returns a `ParsedFeed` with HTTP metadata fields populated:
/// - `status`: HTTP status code (200, 304, etc.)
/// - `href`: Final URL after redirects
/// - `etag`: `ETag` header value (for next request)
/// - `modified`: `Last-Modified` header value (for next request)
/// - `headers`: Full HTTP response headers
///
/// On 304 Not Modified, returns a feed with empty entries but status=304.
///
/// # Errors
///
/// Returns `FeedError::Fetch` with a [`http::FetchError`] if:
/// - The URL is invalid (`InvalidUrl`) or targets a blocked address, including a
///   redirect hop (`BlockedAddress`)
/// - More than 10 redirects are followed (`TooManyRedirects`)
/// - The HTTP status is 4xx or 5xx (`Status`; 304 is not an error)
/// - The decompressed body exceeds `max_feed_size_bytes` (`BodyTooLarge`, 100 MB by default)
/// - A conditional-request header value is invalid (`InvalidHeader`)
/// - Any other network error occurs (`Transport`)
///
/// Other [`FeedError`] variants report a failure to parse the fetched body.
///
/// # Examples
///
/// ```no_run
/// use feedparser_rs::parse_url;
///
/// // First fetch
/// let feed = parse_url("https://example.com/feed.xml", None, None, None).unwrap();
/// println!("Title: {:?}", feed.feed.title);
/// println!("ETag: {:?}", feed.etag);
///
/// // Subsequent fetch with caching
/// let feed2 = parse_url(
///     "https://example.com/feed.xml",
///     feed.etag.as_deref(),
///     feed.modified.as_deref(),
///     None
/// ).unwrap();
///
/// if feed2.status == Some(304) {
///     println!("Feed not modified, use cached version");
/// }
/// ```
#[cfg(feature = "http")]
pub fn parse_url(
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
) -> Result<ParsedFeed> {
    parse_url_with_options(url, etag, modified, user_agent, &ParseOptions::default())
}

/// Parse feed from URL with custom parser limits
///
/// Like `parse_url` but allows specifying custom limits for resource control.
/// HTML sanitization and relative URI resolution use their
/// [`ParseOptions::default`] settings (both enabled); use
/// [`parse_url_with_options`] to control them directly.
///
/// # Errors
///
/// Returns `FeedError::Fetch` if the request fails (see [`parse_url`]) or another
/// [`FeedError`] if parsing fails.
///
/// # Examples
///
/// ```no_run
/// use feedparser_rs::{parse_url_with_limits, ParserLimits};
///
/// let limits = ParserLimits::strict();
/// let feed = parse_url_with_limits(
///     "https://example.com/feed.xml",
///     None,
///     None,
///     None,
///     limits
/// ).unwrap();
/// ```
#[cfg(feature = "http")]
pub fn parse_url_with_limits(
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    limits: ParserLimits,
) -> Result<ParsedFeed> {
    parse_url_with_options(
        url,
        etag,
        modified,
        user_agent,
        &ParseOptions {
            limits,
            ..ParseOptions::default()
        },
    )
}

/// Parse feed from URL with full control over parser behavior
///
/// Like `parse_url` but allows specifying HTML sanitization, relative URI
/// resolution, and resource limits via [`ParseOptions`]. The download stops once the
/// decompressed body exceeds `options.limits.max_feed_size_bytes`.
///
/// The `charset` of the response `Content-Type` takes part in decoding: it ranks
/// below a byte order mark and above the XML declaration, is ignored for JSON
/// bodies, and gives way to UTF-8 or the XML declaration (setting `bozo`) when the
/// bytes contradict it.
///
/// # Errors
///
/// Returns `FeedError::Fetch` if the request fails (see [`parse_url`]) or another
/// [`FeedError`] if parsing fails.
///
/// # Examples
///
/// ```no_run
/// use feedparser_rs::{parse_url_with_options, ParseOptions};
///
/// let options = ParseOptions::default().with_sanitize_html(false);
/// let feed = parse_url_with_options(
///     "https://example.com/feed.xml",
///     None,
///     None,
///     None,
///     &options,
/// ).unwrap();
/// ```
#[cfg(feature = "http")]
pub fn parse_url_with_options(
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    options: &ParseOptions,
) -> Result<ParsedFeed> {
    let client = http::FeedHttpClient::new()?;
    fetch_and_parse(client, url, etag, modified, user_agent, options)
}

/// Fetches through `client`, bounding the download like the parser input, and parses.
#[cfg(feature = "http")]
fn fetch_and_parse(
    client: FeedHttpClient,
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    options: &ParseOptions,
) -> Result<ParsedFeed> {
    let mut client = client.with_max_body_size(options.limits.max_feed_size_bytes);
    if let Some(agent) = user_agent {
        client = client.with_user_agent(agent.to_string());
    }
    let response = client.get(url, etag, modified, None)?;

    if response.status == 304 {
        return Ok(ParsedFeed {
            status: Some(304),
            href: Some(response.url),
            etag: etag.map(String::from),
            modified: modified.map(String::from),
            #[cfg(feature = "http")]
            headers: Some(response.headers),
            encoding: String::from("utf-8"),
            ..Default::default()
        });
    }

    if let Some(status) = http::HttpStatus::new(response.status) {
        return Err(http::FetchError::Status {
            status,
            url: response.url,
        }
        .into());
    }

    feed_from_response(response, options)
}

/// Parses a successful response and carries its HTTP metadata into the feed.
#[cfg(feature = "http")]
fn feed_from_response(response: FeedHttpResponse, options: &ParseOptions) -> Result<ParsedFeed> {
    let content_location = response.headers.get("content-location");
    let base = util::base_url::document_base(&response.url, content_location.map(String::as_str))
        .map_or_else(BaseUrlContext::new, BaseUrlContext::with_base)
        .with_resolve(options.resolve_relative_uris);
    let mut feed = parser::parse_with_base(
        &response.body,
        response.content_type.as_deref(),
        options,
        &base,
    )?;

    feed.status = Some(response.status);
    feed.href = Some(response.url);
    feed.etag = response.etag;
    feed.modified = response.last_modified;
    feed.headers = Some(response.headers);

    Ok(feed)
}

/// Parse `data` as if served with `content_type`; entry point of the `encoding` fuzz target.
///
/// # Errors
///
/// Same as [`parse_with_options`].
#[cfg(fuzzing)]
#[doc(hidden)]
pub fn fuzz_parse_with_content_type(data: &[u8], content_type: Option<&str>) -> Result<ParsedFeed> {
    parser::parse_with_content_type(data, content_type, &ParseOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic() {
        let xml = r#"
            <?xml version="1.0"?>
            <rss version="2.0">
                <channel>
                    <title>Test</title>
                </channel>
            </rss>
        "#;

        let result = parse(xml.as_bytes());
        assert!(result.is_ok());
    }

    #[test]
    fn test_parsed_feed_new() {
        let feed = ParsedFeed::new();
        assert_eq!(feed.encoding, "utf-8");
        assert!(!feed.bozo);
        assert_eq!(feed.version, FeedVersion::Unknown);
    }

    #[test]
    fn test_feed_version_display() {
        assert_eq!(FeedVersion::Rss20.to_string(), "rss20");
        assert_eq!(FeedVersion::Atom10.to_string(), "atom10");
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_feed_from_response_json_author_cap_counts_resolved_bytes() {
        let authors = [r#"{"name":"a","url":"u","avatar":"v"}"#; 8].join(",");
        let body = format!(
            r#"{{"version":"https://jsonfeed.org/version/1.1","title":"t",
            "authors":[{authors}],"items":[{{"id":"1","content_text":"x"}}]}}"#
        );
        for (directory, inherited) in [(String::new(), 8), ("d".repeat(200), 0)] {
            let mut response = response("application/feed+json", body.as_bytes());
            response.url = format!("https://example.com/{directory}/feed.json");

            let feed = feed_from_response(response, &ParseOptions::default()).unwrap();

            assert_eq!(feed.entries[0].authors.len(), inherited, "{directory}");
            assert!(
                feed.feed.authors[0]
                    .uri
                    .as_deref()
                    .unwrap()
                    .starts_with("https://")
            );
        }
    }

    #[cfg(feature = "http")]
    fn response(content_type: &str, body: &[u8]) -> FeedHttpResponse {
        FeedHttpResponse {
            status: 200,
            url: "https://example.com/final.xml".to_string(),
            headers: std::collections::HashMap::from([(
                "content-type".to_string(),
                content_type.to_string(),
            )]),
            body: body.to_vec(),
            etag: Some("\"v1\"".to_string()),
            last_modified: Some("Mon, 01 Jan 2024 00:00:00 GMT".to_string()),
            content_type: Some(content_type.to_string()),
        }
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_feed_from_response_decodes_with_header_charset() -> Result<()> {
        let body = b"<rss version=\"2.0\"><channel><title>\xF0\xD2\xC9\xD7\xC5\xD4</title></channel></rss>";
        let content_type = "application/rss+xml; charset=koi8-r";
        let feed = feed_from_response(response(content_type, body), &ParseOptions::default())?;

        assert_eq!(feed.feed.title.as_deref(), Some("Привет"));
        assert_eq!(feed.encoding, "koi8-r");
        assert!(!feed.bozo);
        assert_eq!(feed.status, Some(200));
        assert_eq!(feed.href.as_deref(), Some("https://example.com/final.xml"));
        assert_eq!(feed.etag.as_deref(), Some("\"v1\""));
        assert_eq!(
            feed.modified.as_deref(),
            Some("Mon, 01 Jan 2024 00:00:00 GMT")
        );
        assert_eq!(
            feed.headers
                .and_then(|headers| headers.get("content-type").cloned())
                .as_deref(),
            Some(content_type)
        );
        Ok(())
    }

    #[cfg(feature = "http")]
    #[test]
    fn test_feed_from_response_reports_encoding_used_not_header_label() -> Result<()> {
        let body = "<rss version=\"2.0\"><channel><title>héllo</title></channel></rss>";
        for label in ["no-such-label", "iso-2022-kr"] {
            let content_type = format!("text/xml; charset={label}");
            let feed = feed_from_response(
                response(&content_type, body.as_bytes()),
                &ParseOptions::default(),
            )?;

            assert_eq!(feed.encoding, "utf-8", "{label}");
            assert_eq!(feed.feed.title.as_deref(), Some("héllo"), "{label}");
        }
        Ok(())
    }
}
