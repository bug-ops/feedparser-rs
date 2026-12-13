//! Acceptance tests for #540: non-ASCII caller input must never panic.

use feedparser_rs::util::encoding::{detect_encoding_with_hint, extract_charset_from_content_type};
use feedparser_rs::util::{date::parse_date, text::parse_rss_person};

/// Lowercasing `İ` changes its byte length, which used to shift the slice offset.
const LENGTH_CHANGING_CONTENT_TYPE: &str = "İİİİİİİİİ; charset=é";

#[test]
fn test_extract_charset_from_content_type_non_ascii_returns_none() {
    assert_eq!(
        extract_charset_from_content_type(LENGTH_CHANGING_CONTENT_TYPE),
        None
    );
}

#[test]
fn test_extract_charset_from_content_type_non_ascii_prefix_keeps_label() {
    assert_eq!(
        extract_charset_from_content_type("İİİİ/xml; charset=koi8-r"),
        Some("KOI8-R")
    );
}

#[test]
fn test_detect_encoding_with_hint_non_ascii_content_type_falls_back_to_utf8() {
    assert_eq!(
        detect_encoding_with_hint(b"<rss/>", Some(LENGTH_CHANGING_CONTENT_TYPE)),
        "UTF-8"
    );
}

// Behaviour pinning for the slicing sites converted by the `string_slice` lint.
#[test]
fn test_parse_rss_person_non_ascii_patterns_keep_parts() {
    for input in ["é@example.com (Ünï Çode)", "Ünï Çode <é@example.com>"] {
        let person = parse_rss_person(input);
        assert_eq!(person.name.as_deref(), Some("Ünï Çode"), "{input}");
        assert_eq!(person.email.as_deref(), Some("é@example.com"), "{input}");
    }

    for unbalanced in ["é)", "é>", "(é", "<é"] {
        assert_eq!(
            parse_rss_person(unbalanced).name.as_deref(),
            Some(unbalanced)
        );
    }
}

#[test]
fn test_parse_date_non_ascii_input_returns_none() {
    for input in [
        "202é-12",
        "2024-é",
        "Mon é  6 12:30:00 2025",
        "éééééééééééééééé",
    ] {
        assert_eq!(parse_date(input), None, "{input}");
    }
}

#[cfg(feature = "http")]
mod http {
    use feedparser_rs::http::FetchError;
    use feedparser_rs::{FeedError, parse_url};
    use std::assert_matches;

    const URL: &str = "https://example.com/";

    // The leading newline makes header validation fail after truncation, before any network I/O.
    #[test]
    fn test_parse_url_etag_split_char_returns_http_error() {
        let etag = format!("\n{}", "é".repeat(600));
        let result = parse_url(URL, Some(&etag), None, None);
        assert_matches!(
            result,
            Err(FeedError::Fetch(FetchError::InvalidHeader { .. }))
        );
    }

    #[test]
    fn test_parse_url_modified_split_char_returns_http_error() {
        let modified = format!("\n{}", "é".repeat(40));
        let result = parse_url(URL, None, Some(&modified), None);
        assert_matches!(
            result,
            Err(FeedError::Fetch(FetchError::InvalidHeader { .. }))
        );
    }
}
