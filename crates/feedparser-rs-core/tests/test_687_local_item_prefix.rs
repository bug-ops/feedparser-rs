//! #687: a foreign `item` whose prefix is declared on itself is not a feed item.

use feedparser_rs::{Result, parse};

#[test]
fn parse_locally_prefixed_item_creates_no_entry() -> Result<()> {
    let feed = parse(
        br#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel><title>T</title></channel><item><title>A</title><x:item xmlns:x="urn:x"><title>X</title></x:item><foo></item><item><title>B</title></item></rdf:RDF>"#,
    )?;
    assert!(feed.bozo);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles, ["A", "B"]);
    Ok(())
}
