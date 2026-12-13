//! #662: a bare `&` in element text keeps the item and the literal `&`, and sets bozo.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

const BARE_AMPERSAND: &str = "Bare ampersand in text";

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

#[test]
fn rss20_item_with_bare_ampersand_is_kept_with_literal_text() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>A</title><description>Fish & Chips</description></item>
<item><title>B</title><description>ok</description></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.bozo_exception.as_deref(), Some(BARE_AMPERSAND));
    assert_eq!(titles(&feed), ["A", "B"]);
    assert_eq!(feed.entries[0].summary.as_deref(), Some("Fish &amp; Chips"));
    Ok(())
}

#[test]
fn rss20_channel_title_with_markup_around_ampersand_is_kept() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>Tom <b>&</b> Jerry</title>
<item><title>A</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("Tom <b>&amp;</b> Jerry"));
    assert_eq!(titles(&feed), ["A"]);
    Ok(())
}

#[test]
fn rss10_item_with_bare_ampersand_is_kept() -> Result<()> {
    let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel rdf:about="http://example.com/"><title>T</title></channel>
<item rdf:about="http://example.com/a"><title>A & B</title></item>
<item rdf:about="http://example.com/c"><title>C</title></item>
</rdf:RDF>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.bozo_exception.as_deref(), Some(BARE_AMPERSAND));
    assert_eq!(titles(&feed), ["A &amp; B", "C"]);
    Ok(())
}

#[test]
fn atom_entry_with_bare_ampersand_is_kept() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>A & B</title><id>a</id></entry>
<entry><title>C</title><id>c</id></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.bozo_exception.as_deref(), Some(BARE_AMPERSAND));
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    assert_eq!(titles(&feed), ["A &amp; B", "C"]);
    Ok(())
}

#[test]
fn several_bare_ampersands_in_one_text_are_all_kept() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>a & b && c &amp; d</title></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(
        feed.feed.title.as_deref(),
        Some("a &amp; b &amp;&amp; c &amp; d")
    );
    Ok(())
}

#[test]
fn ampersand_in_cdata_and_comments_is_untouched() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title><!-- a & b -->
<item><title><![CDATA[A & B]]></title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(titles(&feed), ["A &amp; B"]);
    Ok(())
}

#[test]
fn escaped_ampersand_stays_well_formed() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T &amp; U</title></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(!feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("T &amp; U"));
    Ok(())
}

#[test]
fn atom_xhtml_content_keeps_a_bare_ampersand_escaped() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>A</title><id>a</id><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>Fish & Chips</p></div></content></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    let content = feed.entries[0].content[0].value.as_str();
    assert!(content.contains("Fish &amp; Chips"), "{content}");
    Ok(())
}

#[test]
fn bare_ampersand_does_not_bypass_the_entry_limit() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel>
<item><title>A &</title></item><item><title>B &</title></item><item><title>C &</title></item>
</channel></rss>"#;
    let limits = ParserLimits::default().with_max_entries(2);
    let feed = parse_with_limits(xml, limits)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A &amp;", "B &amp;"]);
    Ok(())
}
