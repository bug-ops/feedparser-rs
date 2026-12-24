//! Holdout tests for #760. Declared in `lib.rs` as `#[cfg(test)] mod acceptance_760_holdout;`.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::collections::HashMap;

use crate::{FeedHttpResponse, ParseOptions, ParsedFeed, feed_from_response};

const FINAL_URL: &str = "https://example.com/dir/feed.xml";

fn fetched(content_type: &str, body: &str, options: &ParseOptions) -> ParsedFeed {
    let response = FeedHttpResponse {
        status: 200,
        url: FINAL_URL.to_string(),
        headers: HashMap::new(),
        body: body.as_bytes().to_vec(),
        etag: None,
        last_modified: None,
        content_type: Some(content_type.to_string()),
    };
    feed_from_response(response, options).expect("the document parses")
}

#[test]
fn test_feed_from_response_item_xml_base_is_relative_to_outer_base() {
    let body = r#"<rss version="2.0"><channel xml:base="c/"><title>t</title>
        <item xml:base="i/"><link>post</link></item>
        <item><link>next</link></item></channel></rss>"#;
    let feed = fetched("application/xml", body, &ParseOptions::default());

    assert_eq!(
        feed.entries[0].link.as_deref(),
        Some("https://example.com/dir/c/i/post")
    );
    assert_eq!(
        feed.entries[1].link.as_deref(),
        Some("https://example.com/dir/c/next")
    );
}

#[test]
fn test_feed_from_response_json_option_off_keeps_references() {
    let body = r#"{"version":"https://jsonfeed.org/version/1.1","title":"t",
        "home_page_url":"/","items":[{"id":"1","url":"/p/1"}]}"#;
    let off = ParseOptions::default().with_resolve_relative_uris(false);
    let on = fetched("application/feed+json", body, &ParseOptions::default());
    let kept = fetched("application/feed+json", body, &off);

    assert_eq!(
        on.entries[0].link.as_deref(),
        Some("https://example.com/p/1")
    );
    assert_eq!(kept.entries[0].link.as_deref(), Some("/p/1"));
    assert_eq!(kept.feed.link.as_deref(), Some("/"));
}

#[test]
fn test_feed_from_response_json_never_joins_into_a_blocked_address() {
    let body = r#"{"version":"https://jsonfeed.org/version/1.1","title":"t",
        "items":[{"id":"1","url":"//127.0.0.1/x","image":"//[2002:7f00:1::]/i"},
        {"id":"2","url":"ok","external_url":"https://example.org/a"}]}"#;
    let feed = fetched("application/feed+json", body, &ParseOptions::default());

    assert_eq!(
        feed.entries[1].link.as_deref(),
        Some("https://example.com/dir/ok")
    );
    for url in [
        feed.entries[0].link.as_deref(),
        feed.entries[0]
            .image
            .as_ref()
            .map(|image| image.url.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        assert!(
            !url.starts_with("https://"),
            "joined to a blocked host: {url}"
        );
    }
}
