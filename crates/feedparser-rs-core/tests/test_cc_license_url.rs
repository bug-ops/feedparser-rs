//! `license` comes from an accepted Creative Commons URL, whether or not its link is kept.

use feedparser_rs::{ParsedFeed, ParserLimits, parse, parse_with_limits};

const NS: &str = r#"xmlns="http://www.w3.org/2005/Atom" xmlns:cc="http://creativecommons.org/ns#" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#""#;

fn atom(body: &str) -> String {
    format!("<feed {NS}>{body}<entry>{body}</entry></feed>")
}

fn licenses(feed: &ParsedFeed) -> [Option<&str>; 2] {
    [
        feed.feed.license.as_deref(),
        feed.entries.first().and_then(|e| e.license.as_deref()),
    ]
}

#[test]
fn rejected_url_does_not_mask_a_later_license_link() {
    let xml = atom(
        r#"<cc:license rdf:resource="javascript:x"/><link rel="license" href="http://ok.example/l"/>"#,
    );
    let feed = parse(xml.as_bytes()).unwrap_or_default();
    assert_eq!(licenses(&feed), [Some("http://ok.example/l"); 2]);
}

#[test]
fn license_is_kept_when_the_link_limit_is_reached() {
    let xml = atom(
        r#"<link href="http://ok.example/a"/><cc:license rdf:resource="http://ok.example/l"/>"#,
    );
    let mut limits = ParserLimits::default();
    limits.max_links_per_feed = 1;
    limits.max_links_per_entry = 1;
    let feed = parse_with_limits(xml.as_bytes(), limits).unwrap_or_default();
    assert_eq!(licenses(&feed), [Some("http://ok.example/l"); 2]);
}
