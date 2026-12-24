//! #740: decisions of the namespace dispatch code that no other test pinned.

use feedparser_rs::{ParsedFeed, Result, parse};

const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";

fn truncated_channel(body: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<rss version="2.0" xmlns:itunes="{ITUNES}"><channel>{body}"#).as_bytes())
}

/// A category reader that misses the end of input would never return.
#[test]
fn feed_truncated_inside_an_open_category_keeps_its_subcategories() -> Result<()> {
    for (body, expected) in [
        (
            r#"<itunes:category text="A"><itunes:category text="B">"#,
            vec!["A", "B"],
        ),
        (r#"<itunes:category><itunes:category text="B">"#, vec!["B"]),
    ] {
        let feed = truncated_channel(body)?;
        assert!(feed.bozo, "{body}");
        let terms: Vec<&str> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, expected, "{body}");
    }
    Ok(())
}

#[test]
fn channel_atom_author_keeps_its_uri() -> Result<()> {
    let feed = parse(
        br#"<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel><atom:author><atom:name>N</atom:name><atom:uri>http://a/n</atom:uri></atom:author></channel></rss>"#,
    )?;
    let uri = feed.feed.authors.first().and_then(|a| a.uri.as_deref());
    assert_eq!(uri, Some("http://a/n"));
    Ok(())
}
