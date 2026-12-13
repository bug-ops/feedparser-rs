//! #671: when reading ends on an unrecoverable error, the item being read is kept.

use feedparser_rs::{ParsedFeed, Result, parse};

fn assert_partial(feed: &ParsedFeed) {
    assert!(feed.bozo);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect();
    assert_eq!(titles, ["A", "B"]);
    assert_eq!(feed.entries[1].link.as_deref(), Some("http://x/"));
}

#[test]
fn rss20_truncated_inside_a_tag_keeps_the_partial_item() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title><item><title>A</title></item><item><title>B</title><link>http://x/</link><desc"#;
    assert_partial(&parse(xml)?);
    Ok(())
}

#[test]
fn atom_truncated_inside_a_tag_keeps_the_partial_entry() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><entry><title>A</title></entry><entry><title>B</title><link href="http://x/"/><summ"#;
    assert_partial(&parse(xml)?);
    Ok(())
}

#[test]
fn rss10_truncated_inside_a_tag_keeps_the_partial_item() -> Result<()> {
    let xml = br#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel><title>T</title></channel><item><title>A</title></item><item><title>B</title><link>http://x/</link><desc"#;
    assert_partial(&parse(xml)?);
    Ok(())
}
