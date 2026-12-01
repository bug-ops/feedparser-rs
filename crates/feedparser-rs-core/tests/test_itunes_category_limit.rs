//! `itunes.categories` respects `max_tags`, and a later podcast attribute problem
//! keeps the first bozo reason.

use feedparser_rs::{ParserLimits, Result, parse, parse_with_limits};

const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:dc="http://purl.org/dc/elements/1.1/""#;

#[test]
fn test_itunes_categories_respect_max_tags() -> Result<()> {
    let categories = r#"<itunes:category text="a"/><itunes:category text="b"><itunes:category text="s"/></itunes:category><itunes:category text="c"/>"#;
    let limits = ParserLimits {
        max_tags: 2,
        ..ParserLimits::default()
    };
    for data in [
        format!(r#"<rss version="2.0" {NS}><channel>{categories}</channel></rss>"#),
        format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}>{categories}</feed>"#),
    ] {
        let feed = parse_with_limits(data.as_bytes(), limits)?;
        let count = feed.feed.itunes.as_ref().map(|i| i.categories.len());
        assert_eq!(count, Some(2), "{data}");
    }
    Ok(())
}

#[test]
fn test_podcast_attribute_problem_keeps_first_bozo_reason() -> Result<()> {
    let data = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}><entry><dc:subject>&nosuch;</dc:subject></entry>
<podcast:follow url="http://a.example/f" url="http://a.example/g"/></feed>"#
    );
    let feed = parse(data.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Unresolvable entity in entry field")
    );
    Ok(())
}
