//! Acceptance tests for #760: relative links of a fetched feed resolve against the
//! document base. The fetch client rejects loopback, so these drive `feed_from_response`
//! and live in the crate. Declared in `lib.rs` as `#[cfg(test)] mod acceptance_760;`.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::collections::HashMap;

use crate::{FeedHttpResponse, ParseOptions, ParsedFeed, feed_from_response};

const FINAL_URL: &str = "https://example.com/dir/feed.xml";

fn fetched_with(
    url: &str,
    content_location: Option<&str>,
    content_type: &str,
    body: &str,
    options: &ParseOptions,
) -> ParsedFeed {
    let mut headers = HashMap::from([("content-type".to_string(), content_type.to_string())]);
    if let Some(location) = content_location {
        headers.insert("content-location".to_string(), location.to_string());
    }
    let response = FeedHttpResponse {
        status: 200,
        url: url.to_string(),
        headers,
        body: body.as_bytes().to_vec(),
        etag: None,
        last_modified: None,
        content_type: Some(content_type.to_string()),
    };
    feed_from_response(response, options).expect("the document parses")
}

fn fetched(url: &str, content_location: Option<&str>, body: &str) -> ParsedFeed {
    fetched_with(
        url,
        content_location,
        "application/xml",
        body,
        &ParseOptions::default(),
    )
}

fn rss(root_attrs: &str, channel_attrs: &str, channel: &str) -> String {
    format!(
        r#"<rss version="2.0"{root_attrs}><channel{channel_attrs}><title>t</title>{channel}</channel></rss>"#
    )
}

fn rss_item(channel_link: &str, item_link: &str) -> String {
    rss(
        "",
        "",
        &format!("<link>{channel_link}</link><item><link>{item_link}</link></item>"),
    )
}

fn item_link(feed: &ParsedFeed) -> Option<&str> {
    feed.entries.first().and_then(|entry| entry.link.as_deref())
}

#[test]
fn test_feed_from_response_rss_links_resolve_against_final_url() {
    let body = rss(
        "",
        "",
        r#"<link>/</link><item><link>/post/1</link>
        <enclosure url="e.mp3" type="audio/mpeg" length="1"/></item>"#,
    );
    let feed = fetched(FINAL_URL, None, &body);

    assert_eq!(feed.feed.link.as_deref(), Some("https://example.com/"));
    assert_eq!(item_link(&feed), Some("https://example.com/post/1"));
    assert_eq!(
        feed.entries[0].enclosures[0].url.as_str(),
        "https://example.com/dir/e.mp3"
    );
}

#[test]
fn test_feed_from_response_final_url_replaces_channel_link_as_base() {
    let body = rss_item("https://blog.example.org/", "post/1");
    let feed = fetched("https://feeds.example.net/f/rss", None, &body);

    assert_eq!(item_link(&feed), Some("https://feeds.example.net/f/post/1"));
}

#[test]
fn test_feed_from_response_content_location_is_the_base() {
    // (Content-Location, expected item link)
    let cases = [
        ("/cl/feed", "https://example.com/cl/post"),
        ("http://other.example/x/", "http://other.example/x/post"),
    ];
    for (location, expected) in cases {
        let feed = fetched(FINAL_URL, Some(location), &rss_item("/", "post"));
        assert_eq!(item_link(&feed), Some(expected), "{location}");
    }
}

#[test]
fn test_feed_from_response_unsafe_content_location_falls_back_to_final_url() {
    for location in [
        "javascript:x",
        "file:///etc/",
        "http://127.0.0.1/a/",
        "http://[2002:7f00:1::]/a/",
    ] {
        let feed = fetched(FINAL_URL, Some(location), &rss_item("/", "post"));
        assert_eq!(
            item_link(&feed),
            Some("https://example.com/dir/post"),
            "{location}"
        );
    }
}

#[test]
fn test_feed_from_response_long_base_drops_query_and_fragment() {
    let url = format!("https://example.com/dir/feed.xml?q={}#f", "a".repeat(600));
    let feed = fetched(&url, None, &rss_item("/", "post"));

    assert_eq!(item_link(&feed), Some("https://example.com/dir/post"));
}

#[test]
fn test_feed_from_response_rss_xml_base_overrides_document_base() {
    let body = rss(
        r#" xml:base="sub/""#,
        "",
        "<link>/</link><item><link>post</link></item>",
    );
    let feed = fetched(FINAL_URL, None, &body);

    assert_eq!(item_link(&feed), Some("https://example.com/dir/sub/post"));
}

#[test]
fn test_feed_from_response_rss10_links_resolve() {
    let body = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
        <channel rdf:about="/ab"><title>t</title><link>/</link></channel>
        <item rdf:about="it"><title>a</title><link>p1</link></item></rdf:RDF>"#;
    let feed = fetched(FINAL_URL, None, body);

    assert_eq!(feed.feed.link.as_deref(), Some("https://example.com/"));
    assert_eq!(item_link(&feed), Some("https://example.com/dir/p1"));
}

#[test]
fn test_feed_from_response_atom_links_resolve() {
    let body = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title><icon>ic.png</icon>
        <link href="/"/><entry><id>e</id><link href="p/1"/></entry></feed>"#;
    let feed = fetched(FINAL_URL, None, body);

    assert_eq!(feed.feed.link.as_deref(), Some("https://example.com/"));
    assert_eq!(
        feed.feed.icon.as_deref(),
        Some("https://example.com/dir/ic.png")
    );
    assert_eq!(item_link(&feed), Some("https://example.com/dir/p/1"));
}

const JSON: &str = r#"{"version":"https://jsonfeed.org/version/1.1","title":"t",
    "home_page_url":"/","feed_url":"f.json","icon":"i.png","favicon":"fav.png",
    "next_url":"n.json","hubs":[{"type":"rssCloud","url":"hub"}],
    "authors":[{"name":"a","url":"me","avatar":"av.png"}],
    "items":[{"id":"1","url":"/p/1","external_url":"x/2","image":"im.png",
    "banner_image":"ban.png","content_html":"<a href='q'>z</a>",
    "attachments":[{"url":"a.mp3","mime_type":"audio/mpeg"}]}]}"#;

fn fetched_json(body: &str, options: &ParseOptions) -> ParsedFeed {
    fetched_with(FINAL_URL, None, "application/feed+json", body, options)
}

fn link_hrefs(links: &[crate::Link]) -> Vec<&str> {
    links.iter().map(|link| link.href.as_str()).collect()
}

#[test]
fn test_feed_from_response_json_feed_urls_resolve() {
    let feed = fetched_json(JSON, &ParseOptions::default());
    let meta = &feed.feed;

    assert_eq!(meta.link.as_deref(), Some("https://example.com/"));
    assert_eq!(meta.icon.as_deref(), Some("https://example.com/dir/i.png"));
    assert_eq!(
        meta.logo.as_deref(),
        Some("https://example.com/dir/fav.png")
    );
    assert_eq!(
        meta.next_url.as_deref(),
        Some("https://example.com/dir/n.json")
    );
    let links = link_hrefs(&meta.links);
    for expected in [
        "https://example.com/",
        "https://example.com/dir/f.json",
        "https://example.com/dir/hub",
    ] {
        assert!(links.contains(&expected), "{expected} not in {links:?}");
    }
    let author = &meta.authors[0];
    assert_eq!(author.uri.as_deref(), Some("https://example.com/dir/me"));
    assert_eq!(
        author.avatar.as_deref(),
        Some("https://example.com/dir/av.png")
    );
}

#[test]
fn test_feed_from_response_json_item_urls_resolve() {
    let feed = fetched_json(JSON, &ParseOptions::default());
    let entry = &feed.entries[0];

    assert_eq!(entry.link.as_deref(), Some("https://example.com/p/1"));
    let links = link_hrefs(&entry.links);
    assert!(
        links.contains(&"https://example.com/dir/x/2"),
        "external_url not in {links:?}"
    );
    assert_eq!(
        entry.image.as_ref().map(|image| image.url.as_str()),
        Some("https://example.com/dir/im.png")
    );
    assert_eq!(
        entry.enclosures[0].url.as_str(),
        "https://example.com/dir/a.mp3"
    );
    assert_eq!(entry.content[0].base.as_deref(), Some(FINAL_URL));
    // Author URLs inherited from the feed are resolved as well.
    assert_eq!(
        entry.authors[0].uri.as_deref(),
        Some("https://example.com/dir/me")
    );
}
