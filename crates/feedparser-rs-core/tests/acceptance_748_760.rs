//! Acceptance tests for the public behaviour of #748 (6to4) and #760 (RSS `xml:base`).

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use feedparser_rs::http::validate_url;
use feedparser_rs::parse;
use feedparser_rs::util::base_url::is_safe_url;

#[test]
fn test_validate_url_6to4_with_blocked_ipv4_is_rejected_like_the_ipv4() {
    // (URL, rule label, reported embedded address)
    let cases = [
        ("http://[2002:7f00:1::]/", "Loopback address", "127.0.0.1"),
        ("http://[2002:a00:1::]/", "Private IP address", "10.0.0.1"),
        (
            "http://[2002:a9fe:a9fe::1]/",
            "Link-local address",
            "169.254.169.254",
        ),
        (
            "http://[2002:e000:1:ffff:ffff:ffff:ffff:ffff]/",
            "Multicast address",
            "224.0.0.1",
        ),
    ];
    for (url, label, ip) in cases {
        let message = validate_url(url).expect_err(url).to_string();
        assert!(
            message.contains(&format!("{label} not allowed: {ip}")),
            "{url}: {message}"
        );
    }
}

#[test]
fn test_is_safe_url_6to4_with_blocked_ipv4_is_unsafe() {
    assert!(!is_safe_url("http://[2002:c0a8:101::]/x"));
}

fn first_item_link(body: &str) -> Option<String> {
    let feed = parse(body.as_bytes()).expect("the document parses");
    feed.entries
        .first()
        .and_then(|entry| entry.link.as_deref().map(String::from))
}

#[test]
fn test_parse_rss_xml_base_on_root_channel_and_item() {
    let cases = [
        r#"<rss version="2.0" xml:base="http://example.org/b/"><channel><item><link>p</link></item></channel></rss>"#,
        r#"<rss version="2.0"><channel xml:base="http://example.org/b/"><item><link>p</link></item></channel></rss>"#,
        r#"<rss version="2.0"><channel><item xml:base="http://example.org/b/"><link>p</link></item></channel></rss>"#,
    ];
    for body in cases {
        assert_eq!(
            first_item_link(body).as_deref(),
            Some("http://example.org/b/p"),
            "{body}"
        );
    }
}

#[test]
fn test_parse_rss_xml_base_wins_over_channel_link() {
    let body = r#"<rss version="2.0" xml:base="http://example.org/b/"><channel>
        <link>http://other.example/</link><item><link>p</link></item></channel></rss>"#;

    assert_eq!(
        first_item_link(body).as_deref(),
        Some("http://example.org/b/p")
    );
}
