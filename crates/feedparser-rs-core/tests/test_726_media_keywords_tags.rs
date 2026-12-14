//! #726: feed-level `media:keywords` are exposed as feed tags.

use feedparser_rs::{ParseOptions, ParsedFeed, ParserLimits, Result, parse, parse_with_options};

fn channel(keywords: &str) -> String {
    format!(
        "<rss version=\"2.0\" xmlns:media=\"http://search.yahoo.com/mrss/\"><channel><media:keywords>{keywords}</media:keywords></channel></rss>"
    )
}

fn terms(feed: &ParsedFeed) -> Vec<&str> {
    feed.feed.tags.iter().map(|t| t.term.as_str()).collect()
}

#[test]
fn keywords_become_feed_tags() -> Result<()> {
    let feed = parse(channel("a, b, c").as_bytes())?;
    assert_eq!(terms(&feed), ["a", "b", "c"]);
    assert_eq!(feed.feed.media_keywords.as_deref(), Some("a, b, c"));
    Ok(())
}

#[test]
fn keywords_are_trimmed_deduplicated_and_skip_empty_terms() -> Result<()> {
    let feed = parse(channel(" a ,, b , a, ").as_bytes())?;
    assert_eq!(terms(&feed), ["a", "b"]);
    Ok(())
}

#[test]
fn keywords_respect_the_tag_limit() -> Result<()> {
    let options = ParseOptions::default().with_limits(ParserLimits::default().with_max_tags(2));
    let feed = parse_with_options(channel("a, b, c").as_bytes(), &options)?;
    assert_eq!(terms(&feed), ["a", "b"]);
    Ok(())
}

#[test]
fn keywords_become_tags_in_rss10_and_atom() -> Result<()> {
    const MEDIA: &str = "xmlns:media=\"http://search.yahoo.com/mrss/\"";
    for document in [
        format!(
            "<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" {MEDIA}><channel><media:keywords>a, b</media:keywords></channel></rdf:RDF>"
        ),
        format!(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\" {MEDIA}><media:keywords>a, b</media:keywords></feed>"
        ),
    ] {
        assert_eq!(
            terms(&parse(document.as_bytes())?),
            ["a", "b"],
            "{document}"
        );
    }
    Ok(())
}
