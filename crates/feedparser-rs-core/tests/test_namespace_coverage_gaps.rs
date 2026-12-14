//! Branches of the namespace dispatch that no other test reads.

use feedparser_rs::{ParsedFeed, parse};

fn parsed(xml: &str) -> ParsedFeed {
    parse(xml.as_bytes()).unwrap_or_default()
}

fn rss(channel: &str) -> ParsedFeed {
    parsed(&format!(
        r#"<rss version="2.0"><channel>{channel}</channel></rss>"#
    ))
}

#[test]
fn unprefixed_license_of_a_channel_and_a_feed() {
    let atom = |body: &str| {
        parsed(&format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom">{body}</feed>"#
        ))
    };
    for build in [&rss as &dyn Fn(&str) -> ParsedFeed, &atom] {
        let feed = build("<license>CC BY</license><title>T</title>");
        assert_eq!(feed.feed.license.as_deref(), Some("CC BY"));
        assert_eq!(feed.feed.title.as_deref(), Some("T"));
        for empty in ["<license/>", "<license></license>"] {
            let feed = build(&format!("{empty}<title>T</title>"));
            assert_eq!(feed.feed.license, None, "{empty}");
            assert_eq!(feed.feed.title.as_deref(), Some("T"), "{empty}");
        }
    }
}

#[test]
fn undeclared_conventional_prefixes_are_read() {
    let feed = rss(
        "<itunes:author>A</itunes:author><geo:lat>1.5</geo:lat><geo:long>2.5</geo:long>\
         <sy:updateFrequency>2</sy:updateFrequency><syn:updateBase>2000-01-01</syn:updateBase>\
         <item><slash:comments>7</slash:comments><wfw:commentRss>http://a.example/c</wfw:commentRss>\
         <thr:total>3</thr:total><georss:point>1.5 2.5</georss:point></item>",
    );
    let author = feed.feed.itunes.as_ref().and_then(|i| i.author.as_deref());
    assert_eq!(author, Some("A"));
    assert_eq!(feed.feed.geo_lat.as_deref(), Some("1.5"));
    assert_eq!(feed.feed.geo_long.as_deref(), Some("2.5"));
    let syndication = feed.feed.syndication.unwrap_or_default();
    assert_eq!(syndication.update_frequency.as_deref(), Some("2"));
    assert_eq!(syndication.update_base.as_deref(), Some("2000-01-01"));
    let entry = &feed.entries[0];
    assert_eq!(entry.slash_comments, Some(7));
    assert_eq!(entry.wfw_comment_rss.as_deref(), Some("http://a.example/c"));
    assert_eq!(entry.thr_total, Some(3));
    assert!(entry.r#where.is_some());
}

#[test]
fn unprefixed_elements_in_a_foreign_default_namespace_are_ignored() {
    let feed = rss(
        r#"<explicit xmlns="urn:x">yes</explicit><license xmlns="urn:x">L</license>
           <item><explicit xmlns="urn:x">yes</explicit><license xmlns="urn:x">L</license></item>"#,
    );
    assert_eq!(feed.feed.license, None);
    assert!(feed.feed.itunes.and_then(|i| i.explicit).is_none());
    assert_eq!(feed.entries[0].license, None);
    assert!(
        feed.entries[0]
            .itunes
            .as_ref()
            .and_then(|i| i.explicit)
            .is_none()
    );
}

#[test]
fn self_closed_feed_author_consumes_nothing() {
    let feed = parsed(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><author/><title>T</title><contributor/><subtitle>S</subtitle><entry><title>E</title></entry></feed>"#,
    );
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    assert_eq!(feed.feed.subtitle.as_deref(), Some("S"));
    assert_eq!(feed.entries.len(), 1);
}

#[test]
fn only_categories_nest_and_close_an_itunes_category() {
    for parent in [r#"<itunes:category text="A">"#, "<itunes:category>"] {
        let feed = parsed(&format!(
            r#"<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>{parent}<other text="X"/><other text="Y"><category text="B"></category></other><category text="C"/></itunes:category><itunes:category text="D"/><title>T</title></channel></rss>"#
        ));
        let terms: Vec<&str> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
        let expected: &[&str] = if parent.contains("text") {
            &["A", "B", "C", "D"]
        } else {
            &["B", "C", "D"]
        };
        assert_eq!(terms, expected, "{parent}");
        assert_eq!(feed.feed.title.as_deref(), Some("T"), "{parent}");
        assert!(!feed.bozo, "{parent}: {:?}", feed.bozo_exception);
    }
}
