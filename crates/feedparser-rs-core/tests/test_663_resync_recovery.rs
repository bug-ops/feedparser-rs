//! #663: an unclosed unknown element or a broken markup declaration keeps the later items.

#[path = "common/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};
use thread_time::thread_time;

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

#[test]
fn rss20_unclosed_unknown_element_keeps_following_items() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title><foo><item><title>A</title></item><item><title>B</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn rss10_unclosed_unknown_element_keeps_following_items() -> Result<()> {
    let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel rdf:about="http://example.com/"><title>T</title></channel>
<foo><item rdf:about="http://example.com/a"><title>A</title></item>
<item rdf:about="http://example.com/b"><title>B</title></item></rdf:RDF>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn atom_unclosed_unknown_element_keeps_following_entries() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><foo>
<entry><title>A</title><id>a</id></entry><entry><title>B</title><id>b</id></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn nul_after_cdata_opener_loses_only_the_broken_item() -> Result<()> {
    let xml = b"<rss version=\"2.0\"><channel><title>T</title><item><title>A</title><description><![CDATA\0 broken</description></item><item><title>B</title></item><item><title>C</title></item></channel></rss>";
    let feed = parse(xml)?;
    assert!(feed.bozo);
    let found = titles(&feed);
    assert!(found.ends_with(&["B", "C"]), "{found:?}");
    Ok(())
}

#[test]
fn corrupted_byte_in_a_title_tag_keeps_the_items() -> Result<()> {
    let mut xml = br#"<rss version="2.0"><channel><title"#.to_vec();
    xml.push(0xFF);
    xml.extend_from_slice(
        br"Hacker News</title><item><title>A</title></item><item><title>B</title></item></channel></rss>",
    );
    let feed = parse(&xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn well_formed_atom_entry_inside_xhtml_is_not_split() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>A</title><id>a</id><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>use <entry>x</entry></p></div></content></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(titles(&feed), ["A"]);
    Ok(())
}

#[test]
fn well_formed_rss_item_inside_a_foreign_element_is_not_split() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title>
<item><title>A</title><x:list xmlns:x="urn:x"><item>inner</item></x:list><link>http://a/</link></item>
</channel></rss>"#;
    let feed = parse(xml)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(titles(&feed), ["A"]);
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://a/"));
    Ok(())
}

#[test]
fn broken_atom_feed_with_xhtml_entry_has_no_phantom_entry() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><foo></bar>
<entry><title>A</title><id>a</id><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p><entry>x</entry> y</p></div></content></entry>
<entry><title>B</title><id>b</id></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    let content = feed.entries[0].content[0].value.as_str();
    assert!(content.contains('y'), "{content}");
    Ok(())
}

#[test]
fn broken_rss_feed_with_item_inside_a_foreign_element_has_no_phantom_item() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title><foo></bar>
<item><title>A</title><x:list xmlns:x="urn:x"><item>inner</item></x:list><link>http://a/</link></item>
<item><title>B</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://a/"));
    Ok(())
}

#[test]
fn rss_prefixed_item_name_does_not_cut_an_item_short() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><title>T</title><foo>
<item><title>A</title><x:list xmlns:x="urn:x"><x:item>i</x:item></x:list><link>http://a/</link></item>
<item><title>B</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    assert_eq!(feed.feed.link, None);
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://a/"));
    Ok(())
}

#[test]
fn atom_prefixed_entry_name_does_not_cut_an_entry_short() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><foo>
<entry><title>A</title><y:list xmlns:y="urn:y"><y:entry>i</y:entry></y:list><id>1</id></entry>
<entry><title>B</title><id>2</id></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    assert_eq!(feed.feed.id, None);
    assert_eq!(feed.entries[0].id.as_deref(), Some("1"));
    Ok(())
}

#[test]
fn entry_inside_an_unclosed_entry_is_not_nested() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title>
<entry><title>A</title><id>a</id>
<entry><title>B</title><id>b</id></entry></feed>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn truncated_feed_keeps_earlier_data_and_is_bozo() -> Result<()> {
    let xml =
        br#"<rss version="2.0"><channel><title>T</title><item><title>A</title></item><item><ti"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    // The item cut off mid-tag is kept with what was read of it (#671).
    assert_eq!(titles(&feed), ["A", ""]);
    Ok(())
}

#[test]
fn entry_limit_still_applies_after_implied_ends() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel><foo><item><title>A</title></item><item><title>B</title></item><item><title>C</title></item></channel></rss>"#;
    let limits = ParserLimits::default().with_max_entries(2);
    let feed = parse_with_limits(xml, limits)?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 2);
    Ok(())
}

#[test]
fn repeated_unclosed_markup_terminates_quickly() -> Result<()> {
    let mut xml =
        br#"<rss version="2.0"><channel><title>T</title><item><title>A</title></item>"#.to_vec();
    xml.extend(b"<![CDATA[".repeat(100_000));
    let (parsed, elapsed) = thread_time(|| parse(&xml));
    let feed = parsed?;
    assert!(feed.bozo);
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    assert_eq!(titles(&feed), ["A"]);
    Ok(())
}
