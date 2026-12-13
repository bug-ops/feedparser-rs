//! #698: every RSS author element is listed in `authors` and the last one wins.

use feedparser_rs::{Entry, ParserLimits, Result, parse, parse_with_limits};

const DOC_NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:dc="http://purl.org/dc/elements/1.1/""#;

fn document(body: &str) -> String {
    format!("<rss version=\"2.0\" {DOC_NS}><channel><item>{body}</item></channel></rss>")
}

fn item(body: &str) -> Result<Entry> {
    Ok(parse(document(body).as_bytes())?.entries.remove(0))
}

fn names(entry: &Entry) -> Vec<&str> {
    entry
        .authors
        .iter()
        .filter_map(|a| a.name.as_deref())
        .collect()
}

#[test]
fn parse_author_then_itunes_author_lists_both_and_last_wins() -> Result<()> {
    let e = item("<author>a@b.c (N)</author><itunes:author>IT</itunes:author>")?;
    assert_eq!(names(&e), ["N", "IT"]);
    assert_eq!(e.author.as_deref(), Some("IT"));
    Ok(())
}

#[test]
fn parse_rss_author_alone_fills_authors() -> Result<()> {
    let e = item("<author>a@b.c (N)</author>")?;
    assert_eq!(names(&e), ["N"]);
    assert_eq!(e.author.as_deref(), Some("a@b.c (N)"));
    Ok(())
}

#[test]
fn parse_dc_creator_before_author_does_not_win() -> Result<()> {
    let e = item("<dc:creator>D</dc:creator><author>A</author>")?;
    assert_eq!(e.author.as_deref(), Some("A"));
    assert_eq!(names(&e), ["D", "A"]);
    Ok(())
}

#[test]
fn parse_with_limits_authors_are_bounded() -> Result<()> {
    let mut limits = ParserLimits::default();
    limits.max_authors = 1;
    let feed = parse_with_limits(
        document("<author>A</author><itunes:author>B</itunes:author>").as_bytes(),
        limits,
    )?;
    assert_eq!(names(&feed.entries[0]), ["A"]);
    Ok(())
}
