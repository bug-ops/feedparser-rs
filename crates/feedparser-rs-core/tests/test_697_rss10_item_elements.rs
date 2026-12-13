//! #697: RSS 1.0 items get the summary fallback, enclosures and iTunes fields of RSS 2.0.

use feedparser_rs::{Result, parse};

#[test]
fn parse_rss10_item_content_author_and_enclosure_are_extracted() -> Result<()> {
    let feed = parse(
        br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>T</title></channel><item><content:encoded>&lt;p&gt;hi&lt;/p&gt;</content:encoded><itunes:author>IA</itunes:author><enclosure url="http://a/e" type="a/b" length="1"/></item></rdf:RDF>"#,
    )?;
    let e = &feed.entries[0];
    assert_eq!(e.summary.as_deref(), Some("<p>hi</p>"));
    assert_eq!(e.author.as_deref(), Some("IA"));
    assert_eq!(e.enclosures.len(), 1);
    assert_eq!(e.enclosures[0].url.as_str(), "http://a/e");
    assert!(
        e.links
            .iter()
            .any(|l| l.rel.as_deref() == Some("enclosure"))
    );
    Ok(())
}
