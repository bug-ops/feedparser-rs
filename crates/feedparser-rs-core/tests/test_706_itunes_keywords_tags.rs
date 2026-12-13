//! #706: `itunes:keywords` are exposed as tags, deduplicated with other tags.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, Tag, parse, parse_with_limits};

const SCHEME: &str = "http://www.itunes.com/";
const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd""#;

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(format!("<rss version=\"2.0\" {NS}><channel>{channel}</channel></rss>").as_bytes())
}

fn triples(tags: &[Tag]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    tags.iter()
        .map(|t| (t.term.as_str(), t.scheme.as_deref(), t.label.as_deref()))
        .collect()
}

#[test]
fn parse_item_keywords_become_itunes_tags() -> Result<()> {
    let feed = rss("<item><itunes:keywords>a, b,,</itunes:keywords></item>")?;
    assert_eq!(
        triples(&feed.entries[0].tags),
        [("a", Some(SCHEME), None), ("b", Some(SCHEME), None)]
    );
    Ok(())
}

#[test]
fn parse_atom_entry_keywords_become_itunes_tags() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><entry><itunes:keywords>a,b</itunes:keywords></entry></feed>"
    );
    assert_eq!(parse(xml.as_bytes())?.entries[0].tags.len(), 2);
    Ok(())
}

#[test]
fn parse_feed_keywords_become_tags_once() -> Result<()> {
    let feed = rss("<itunes:keywords>a,b</itunes:keywords><itunes:keywords>a</itunes:keywords>")?;
    assert_eq!(
        triples(&feed.feed.tags),
        [("a", Some(SCHEME), None), ("b", Some(SCHEME), None)]
    );
    Ok(())
}

#[test]
fn parse_duplicate_categories_collapse() -> Result<()> {
    let feed = rss("<item><category>x</category><category>x</category></item>")?;
    assert_eq!(feed.entries[0].tags.len(), 1);
    Ok(())
}

#[test]
fn parse_with_limits_keyword_tags_are_bounded() -> Result<()> {
    let mut limits = ParserLimits::default();
    limits.max_tags = 1;
    let xml = format!(
        "<rss version=\"2.0\" {NS}><channel><item><itunes:keywords>a,b,c</itunes:keywords></item></channel></rss>"
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert_eq!(triples(&feed.entries[0].tags), [("a", Some(SCHEME), None)]);
    Ok(())
}
