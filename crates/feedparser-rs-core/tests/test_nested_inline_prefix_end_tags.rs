//! A prefix declared on a nested element must also pair up with its explicit end tag.

use feedparser_rs::{ParsedFeed, parse};

const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";

fn categories(channel: &str) -> [ParsedFeed; 2] {
    let rss = format!(
        r#"<rss version="2.0" xmlns:itunes="{ITUNES}"><channel><title>T</title>{channel}<itunes:author>AU</itunes:author><item><title>e</title></item></channel></rss>"#
    );
    let atom = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:itunes="{ITUNES}"><title>T</title>{channel}<itunes:author>AU</itunes:author><entry><title>e</title></entry></feed>"#
    );
    [rss, atom].map(|xml| parse(xml.as_bytes()).unwrap_or_default())
}

fn assert_categories(channel: &str, expected: &[&str]) {
    for feed in categories(channel) {
        assert!(!feed.bozo, "{channel}: {:?}", feed.bozo_exception);
        assert_eq!(feed.entries.len(), 1, "{channel}");
        let terms: Vec<&str> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, expected, "{channel}");
        let author = feed.feed.itunes.and_then(|itunes| itunes.author);
        assert_eq!(author.as_deref(), Some("AU"), "{channel}");
    }
}

#[test]
fn inline_prefix_category_with_an_end_tag() {
    let child = format!(r#"<x:category xmlns:x="{ITUNES}" text="B"></x:category>"#);
    assert_categories(
        &format!(
            r#"<itunes:category text="A">{child}</itunes:category><itunes:category text="C"/>"#
        ),
        &["A", "B", "C"],
    );
    assert_categories(
        &format!(r#"<itunes:category>{child}</itunes:category><itunes:category text="C"/>"#),
        &["B", "C"],
    );
}

#[test]
fn textless_inline_prefix_category_with_children() {
    let child = format!(
        r#"<x:category xmlns:x="{ITUNES}"><x:category text="B"></x:category></x:category>"#
    );
    for parent in [r#"<itunes:category text="A">"#, "<itunes:category>"] {
        let channel = format!(r#"{parent}{child}</itunes:category><itunes:category text="C"/>"#);
        let expected: &[&str] = if parent.contains("text") {
            &["A", "B", "C"]
        } else {
            &["B", "C"]
        };
        assert_categories(&channel, expected);
    }
}

#[test]
fn foreign_category_with_an_end_tag_closes_nothing() {
    assert_categories(
        r#"<itunes:category text="A"><x:category xmlns:x="urn:other" text="B"></x:category><itunes:category text="D"></itunes:category></itunes:category><itunes:category text="C"/>"#,
        &["A", "D", "C"],
    );
}

#[test]
fn inline_prefix_media_with_end_tags_in_a_group() {
    let xml = br#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel><item><title>i</title><media:group><m:content xmlns:m="http://search.yahoo.com/mrss/" url="http://a/1.mp4"><m:thumbnail url="http://a/t.jpg"></m:thumbnail></m:content><media:content url="http://a/2.mp4"></media:content></media:group><link>http://a/after</link></item></channel></rss>"#;
    let feed = parse(xml).unwrap_or_default();
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    let entry = &feed.entries[0];
    assert_eq!(entry.media_content.len(), 2);
    assert_eq!(entry.media_thumbnail.len(), 1);
    assert_eq!(entry.link.as_deref(), Some("http://a/after"));
}
