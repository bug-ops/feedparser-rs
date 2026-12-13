//! #668: an unclosed element inside an item does not swallow the following items.

use feedparser_rs::{ParsedFeed, Result, parse};

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

const FOUR: [&str; 4] = ["One", "Two", "Three", "Four"];

#[test]
fn rss20_unclosed_elements_inside_item_keep_following_items() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>One</title></item>
<item><title>Two</title><foo><bar>
<item><title>Three</title></item>
<item><title>Four</title></item>
</channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), FOUR);
    Ok(())
}

#[test]
fn atom_unclosed_elements_inside_entry_keep_following_entries() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>One</title></entry>
<entry><title>Two</title><foo><bar>
<entry><title>Three</title></entry>
<entry><title>Four</title></entry>
</feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), FOUR);
    Ok(())
}

#[test]
fn rss10_unclosed_elements_inside_item_keep_following_items() -> Result<()> {
    let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel><title>T</title></channel>
<item><title>One</title></item>
<item><title>Two</title><foo><bar>
<item><title>Three</title></item>
<item><title>Four</title></item>
</rdf:RDF>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), FOUR);
    Ok(())
}

#[test]
fn properly_closed_foreign_container_adds_no_entry() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>A</title><x><y><item><title>Inner</title></item></x><link>http://a/</link></item>
<item><title>B</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://a/"));
    Ok(())
}

#[test]
fn item_directly_inside_a_nested_item_adds_no_entry() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>A</title><content><item><item><title>X</title></item></item></content></item>
<item><title>B</title></item><bad></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn item_that_closes_itself_keeps_its_nested_item_inside() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>A</title><x><item><title>Inner</title></item><link>http://a/</link></item>
<item><title>B</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}
