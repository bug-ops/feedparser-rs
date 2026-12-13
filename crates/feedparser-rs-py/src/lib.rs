//! `PyO3` bindings exposing the `feedparser-rs` core as the `feedparser_rs` Python module.
#![forbid(unsafe_code)]

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyModule, PyString};

use feedparser_rs as core;

mod error;
mod fetch_error;
mod limits;
mod pickle;
mod source;
mod types;

use error::convert_feed_error;
use limits::PyParserLimits;
use source::{Document, read_document};
use types::PyParsedFeed;

#[pymodule(gil_used = false)]
#[expect(
    clippy::used_underscore_items,
    reason = "the leading underscore is the maturin `module-name`; `PyO3` calls it by that name"
)]
fn _feedparser_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(parse, m)?)?;
    m.add_function(wrap_pyfunction!(parse_with_limits, m)?)?;
    #[cfg(feature = "http")]
    m.add_function(wrap_pyfunction!(parse_url, m)?)?;
    #[cfg(feature = "http")]
    m.add_function(wrap_pyfunction!(parse_url_with_limits, m)?)?;
    m.add_function(wrap_pyfunction!(detect_format, m)?)?;
    fetch_error::register_exceptions(m)?;
    pickle::register(m)?;
    m.add_class::<PyParsedFeed>()?;
    m.add_class::<PyParserLimits>()?;
    m.add_class::<types::geo::PyGeoLocation>()?;
    m.add_class::<types::media::PyMediaThumbnail>()?;
    m.add_class::<types::media::PyMediaContent>()?;
    m.add_class::<types::media::PyMediaCredit>()?;
    m.add_class::<types::media::PyMediaCopyright>()?;
    m.add_class::<types::media::PyMediaRating>()?;
    m.add_class::<types::podcast::PyItunesFeedMeta>()?;
    m.add_class::<types::podcast::PyItunesEntryMeta>()?;
    m.add_class::<types::podcast::PyItunesOwner>()?;
    m.add_class::<types::podcast::PyItunesCategory>()?;
    m.add_class::<types::podcast::PyPodcastMeta>()?;
    m.add_class::<types::podcast::PyPodcastTranscript>()?;
    m.add_class::<types::podcast::PyPodcastFunding>()?;
    m.add_class::<types::podcast::PyPodcastPerson>()?;
    m.add_class::<types::podcast::PyPodcastChapters>()?;
    m.add_class::<types::podcast::PyPodcastSoundbite>()?;
    m.add_class::<types::podcast::PyPodcastEntryMeta>()?;
    m.add_class::<types::podcast::PyPodcastValue>()?;
    m.add_class::<types::podcast::PyPodcastValueRecipient>()?;
    m.add_class::<types::podcast::PyPodcastValueTimeSplit>()?;
    m.add_class::<types::podcast::PyPodcastRemoteItem>()?;
    m.add_class::<types::podcast::PyPodcastChat>()?;
    m.add_class::<types::podcast::PyPodcastLocation>()?;
    m.add_class::<types::podcast::PyPodcastTxt>()?;
    m.add_class::<types::podcast::PyPodcastUpdateFrequency>()?;
    m.add_class::<types::podcast::PyPodcastFollow>()?;
    m.add_class::<types::podcast::PyPodcastSocialInteract>()?;
    m.add_class::<types::podcast::PyPodcastAlternateEnclosure>()?;
    m.add_class::<types::podcast::PyPodcastAlternateEnclosureSource>()?;
    m.add_class::<types::podcast::PyPodcastIntegrity>()?;
    m.add_class::<types::thread::PyInReplyTo>()?;
    m.add_class::<types::common::PyCloud>()?;
    m.add_class::<types::common::PyTextInput>()?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}

/// Parse an RSS/Atom/JSON Feed from bytes, string, or URL
///
/// Automatically detects whether `source` is a URL (http://, https://) or content.
/// For URLs, fetches and parses the feed. For content, parses directly.
///
/// # Arguments
///
/// * `source` - URL string, feed content string, bytes, or an object with a `read` method
/// * `etag` - Optional `ETag` from previous fetch (for URLs with conditional GET)
/// * `modified` - Optional Last-Modified timestamp (for URLs with conditional GET)
/// * `user_agent` - Optional custom User-Agent header (for URLs)
///
/// # Arguments (continued)
///
/// * `sanitize_html` - Sanitize HTML in feed entries to prevent XSS (default: True)
/// * `resolve_relative_uris` - Resolve relative URLs against the feed's base URL (default: True)
///
/// # Examples
///
/// ```python
/// import feedparser_rs
///
/// # Parse from URL (auto-detected)
/// feed = feedparser_rs.parse("https://example.com/feed.xml")
///
/// # Parse from content
/// feed = feedparser_rs.parse("<rss>...</rss>")
///
/// # Parse from URL with caching
/// feed = feedparser_rs.parse(
///     "https://example.com/feed.xml",
///     etag=cached_etag,
///     modified=cached_modified
/// )
///
/// # Trust the feed source and skip HTML sanitization
/// feed = feedparser_rs.parse("<rss>...</rss>", sanitize_html=False)
/// ```
#[pyfunction]
#[pyo3(signature = (source, /, etag=None, modified=None, user_agent=None, sanitize_html=true, resolve_relative_uris=true))]
fn parse(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    sanitize_html: bool,
    resolve_relative_uris: bool,
) -> PyResult<PyParsedFeed> {
    parse_internal(
        py,
        source,
        etag,
        modified,
        user_agent,
        None,
        sanitize_html,
        resolve_relative_uris,
    )
}

/// Parse with custom resource limits for `DoS` protection
///
/// Like `parse()` but allows specifying custom limits for untrusted feeds.
///
/// # Arguments
///
/// * `source` - URL string, feed content string, bytes, or an object with a `read` method
/// * `etag` - Optional `ETag` from previous fetch (for URLs)
/// * `modified` - Optional Last-Modified timestamp (for URLs)
/// * `user_agent` - Optional custom User-Agent header (for URLs)
/// * `limits` - Optional parser limits for `DoS` protection
/// * `sanitize_html` - Sanitize HTML in feed entries to prevent XSS (default: True)
/// * `resolve_relative_uris` - Resolve relative URLs against the feed's base URL (default: True)
///
/// # Examples
///
/// ```python
/// import feedparser_rs
///
/// limits = feedparser_rs.ParserLimits.strict()
///
/// # Parse from URL with limits
/// feed = feedparser_rs.parse_with_limits(
///     "https://example.com/feed.xml",
///     limits=limits
/// )
///
/// # Parse from content with limits
/// feed = feedparser_rs.parse_with_limits("<rss>...</rss>", limits=limits)
/// ```
#[pyfunction]
#[pyo3(signature = (source, /, etag=None, modified=None, user_agent=None, limits=None, sanitize_html=true, resolve_relative_uris=true))]
#[expect(
    clippy::too_many_arguments,
    reason = "each parameter is a keyword argument of the Python signature"
)]
fn parse_with_limits(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    limits: Option<&PyParserLimits>,
    sanitize_html: bool,
    resolve_relative_uris: bool,
) -> PyResult<PyParsedFeed> {
    parse_internal(
        py,
        source,
        etag,
        modified,
        user_agent,
        limits,
        sanitize_html,
        resolve_relative_uris,
    )
}

/// Internal parse function that handles both URL and content sources
#[expect(
    clippy::too_many_arguments,
    reason = "forwards the keyword arguments of the Python signature one to one"
)]
#[cfg_attr(
    not(feature = "http"),
    expect(
        unused_variables,
        reason = "conditional-GET arguments only reach the fetcher with the http feature"
    )
)]
fn parse_internal(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    limits: Option<&PyParserLimits>,
    sanitize_html: bool,
    resolve_relative_uris: bool,
) -> PyResult<PyParsedFeed> {
    let parser_limits = limits.map_or_default(limits::PyParserLimits::to_core_limits);
    let options = core::ParseOptions::default()
        .with_limits(parser_limits)
        .with_sanitize_html(sanitize_html)
        .with_resolve_relative_uris(resolve_relative_uris);

    // Size checks run before a conversion that would copy an oversized source.
    if let Ok(s) = source.cast::<PyString>() {
        let is_url = s
            .call_method1("startswith", (("http://", "https://"),))?
            .extract::<bool>()?;
        if is_url {
            // Handle URL - requires http feature
            #[cfg(feature = "http")]
            {
                let url = s.to_str()?;
                let parsed = py
                    .detach(|| {
                        core::parse_url_with_options(url, etag, modified, user_agent, &options)
                    })
                    .map_err(convert_feed_error)?;
                return PyParsedFeed::from_core(py, parsed);
            }
            #[cfg(not(feature = "http"))]
            {
                return Err(pyo3::exceptions::PyNotImplementedError::new_err(
                    "URL fetching requires the 'http' feature. Build with: maturin develop --features http",
                ));
            }
        }

        // Code points never outnumber UTF-8 bytes; the core rechecks the byte length.
        check_source_size(&options.limits, s.len()?)?;
        return parse_text(py, s.to_str()?, &options);
    }

    if let Ok(b) = source.cast::<PyBytes>() {
        let bytes = b.as_bytes();
        check_source_size(&options.limits, bytes.len())?;
        return parse_bytes(py, bytes, &options);
    }

    if source.hasattr("read")? {
        return match read_document(source, &options.limits)? {
            Document::Text(text) => parse_text(py, &text, &options),
            Document::Bytes(bytes) => parse_bytes(py, &bytes, &options),
        };
    }

    // Other buffers, such as `bytearray`
    if let Ok(len) = source.len() {
        check_source_size(&options.limits, len)?;
    }
    if let Ok(b) = source.extract::<Vec<u8>>() {
        return parse_bytes(py, &b, &options);
    }

    Err(pyo3::exceptions::PyTypeError::new_err(
        "source must be str, bytes, URL, or an object with a read method",
    ))
}

fn parse_text(py: Python<'_>, text: &str, options: &core::ParseOptions) -> PyResult<PyParsedFeed> {
    let parsed = py
        .detach(|| core::parse_str_with_options(text, options))
        .map_err(convert_feed_error)?;
    PyParsedFeed::from_core(py, parsed)
}

fn parse_bytes(
    py: Python<'_>,
    bytes: &[u8],
    options: &core::ParseOptions,
) -> PyResult<PyParsedFeed> {
    let parsed = py
        .detach(|| core::parse_with_options(bytes, options))
        .map_err(convert_feed_error)?;
    PyParsedFeed::from_core(py, parsed)
}

/// Raises the same `ValueError` as the core's size check.
fn check_source_size(limits: &core::ParserLimits, len: usize) -> PyResult<()> {
    // The message leaves out `len`: a `read()` source is abandoned before its size is known.
    limits.check_feed_size(len).map_err(|_| {
        convert_feed_error(core::FeedError::InvalidFormat(format!(
            "Feed size exceeds maximum ({} bytes)",
            limits.max_feed_size_bytes
        )))
    })
}

/// Detect feed format without full parsing
#[pyfunction]
#[pyo3(signature = (source, /))]
fn detect_format(source: &Bound<'_, PyAny>) -> PyResult<String> {
    let bytes: Vec<u8> = if let Ok(s) = source.extract::<String>() {
        s.into_bytes()
    } else if let Ok(b) = source.extract::<Vec<u8>>() {
        b
    } else {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "source must be str or bytes",
        ));
    };
    Ok(core::detect_format(&bytes).to_string())
}

/// Parse feed from HTTP/HTTPS URL with conditional GET support
///
/// Fetches the feed from the given URL and parses it. Supports conditional GET
/// using `ETag` and Last-Modified headers for bandwidth-efficient caching.
///
/// # Arguments
///
/// * `url` - HTTP or HTTPS URL to fetch
/// * `etag` - Optional `ETag` from previous fetch for conditional GET
/// * `modified` - Optional Last-Modified timestamp from previous fetch
/// * `user_agent` - Optional custom User-Agent header
///
/// # Returns
///
/// Returns a `FeedParserDict` with HTTP metadata fields populated:
/// - `status`: HTTP status code (200, 304, etc.)
/// - `href`: Final URL after redirects
/// - `etag`: `ETag` header value (for next request)
/// - `modified`: Last-Modified header value (for next request)
/// - `headers`: Full HTTP response headers
///
/// On 304 Not Modified, returns a feed with empty entries but status=304.
///
/// # Examples
///
/// ```python
/// import feedparser_rs
///
/// # First fetch
/// feed = feedparser_rs.parse_url("https://example.com/feed.xml")
/// print(feed.feed.title)
/// print(f"ETag: {feed.etag}")
///
/// # Subsequent fetch with caching
/// feed2 = feedparser_rs.parse_url(
///     "https://example.com/feed.xml",
///     etag=feed.etag,
///     modified=feed.modified
/// )
///
/// if feed2.status == 304:
///     print("Feed not modified, use cached version")
/// ```
#[cfg(feature = "http")]
#[pyfunction]
#[pyo3(signature = (url, etag=None, modified=None, user_agent=None, sanitize_html=true, resolve_relative_uris=true))]
fn parse_url(
    py: Python<'_>,
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    sanitize_html: bool,
    resolve_relative_uris: bool,
) -> PyResult<PyParsedFeed> {
    let options = core::ParseOptions::default()
        .with_sanitize_html(sanitize_html)
        .with_resolve_relative_uris(resolve_relative_uris);
    let parsed = py
        .detach(|| core::parse_url_with_options(url, etag, modified, user_agent, &options))
        .map_err(convert_feed_error)?;
    PyParsedFeed::from_core(py, parsed)
}

/// Parse feed from URL with custom resource limits
///
/// Like `parse_url` but allows specifying custom limits for `DoS` protection.
///
/// # Examples
///
/// ```python
/// import feedparser_rs
///
/// limits = feedparser_rs.ParserLimits.strict()
/// feed = feedparser_rs.parse_url_with_limits(
///     "https://example.com/feed.xml",
///     limits=limits
/// )
/// ```
#[cfg(feature = "http")]
#[pyfunction]
#[pyo3(signature = (url, etag=None, modified=None, user_agent=None, limits=None, sanitize_html=true, resolve_relative_uris=true))]
#[expect(
    clippy::too_many_arguments,
    reason = "each parameter is a keyword argument of the Python signature"
)]
fn parse_url_with_limits(
    py: Python<'_>,
    url: &str,
    etag: Option<&str>,
    modified: Option<&str>,
    user_agent: Option<&str>,
    limits: Option<&PyParserLimits>,
    sanitize_html: bool,
    resolve_relative_uris: bool,
) -> PyResult<PyParsedFeed> {
    let parser_limits = limits.map_or_default(limits::PyParserLimits::to_core_limits);
    let options = core::ParseOptions::default()
        .with_limits(parser_limits)
        .with_sanitize_html(sanitize_html)
        .with_resolve_relative_uris(resolve_relative_uris);
    let parsed = py
        .detach(|| core::parse_url_with_options(url, etag, modified, user_agent, &options))
        .map_err(convert_feed_error)?;
    PyParsedFeed::from_core(py, parsed)
}
