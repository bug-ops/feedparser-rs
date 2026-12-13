//! #669: recovery from an unclosed CDATA section does not merge the broken item with the next ones.

use feedparser_rs::{ParsedFeed, Result, parse};

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

fn assert_split(feed: &ParsedFeed) {
    assert!(feed.bozo);
    let found = titles(feed);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].starts_with('R'), "{found:?}");
    assert_eq!(&found[1..], ["Four", "Five"]);
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(!summary.contains("Four"), "{summary}");
}

#[test]
fn rss20_unclosed_cdata_keeps_following_items_separate() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>R&D</title><description><![CDATA[ unclosed
<item><title>Four</title></item>
<item><title>Five</title></item>
</channel></rss>"#;
    assert_split(&parse(xml)?);
    Ok(())
}

#[test]
fn atom_unclosed_cdata_keeps_following_entries_separate() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>R&D</title><summary><![CDATA[ unclosed
<entry><title>Four</title></entry>
<entry><title>Five</title></entry>
</feed>"#;
    assert_split(&parse(xml)?);
    Ok(())
}

#[test]
fn rss10_unclosed_cdata_keeps_following_items_separate() -> Result<()> {
    let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel><title>T</title></channel>
<item><title>R&D</title><description><![CDATA[ unclosed
<item><title>Four</title></item>
<item><title>Five</title></item>
</rdf:RDF>"#;
    assert_split(&parse(xml)?);
    Ok(())
}

#[test]
fn restart_followed_by_unclosed_element_keeps_all_items() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>R</title><description><![CDATA[ unclosed</description></item>
<item><title>Four</title></item>
<item><title>Two</title><foo><bar>
<item><title>Five</title></item>
<item><title>Six</title></item>
</channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["R", "Four", "Two", "Five", "Six"]);
    Ok(())
}
