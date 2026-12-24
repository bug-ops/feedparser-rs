//! Acceptance tests for the `Source.base` contract of #768.

use feedparser_rs::{Result, parse};

fn atom(feed_attributes: &str, source_attributes: &str) -> String {
    format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"{feed_attributes}>\
         <entry><source{source_attributes}><title>s</title></source></entry></feed>"
    )
}

fn source_base(xml: &str) -> Result<Option<String>> {
    let feed = parse(xml.as_bytes())?;
    let source = feed.entries[0].source.as_ref();
    Ok(source.and_then(|s| s.base.as_deref().map(String::from)))
}

#[test]
fn parse_records_the_base_in_effect_for_an_atom_source() -> Result<()> {
    let inherited = atom(" xml:base=\"http://example.org/b/\"", "");
    assert_eq!(
        source_base(&inherited)?.as_deref(),
        Some("http://example.org/b/")
    );
    let own = atom(" xml:base=\"http://example.org/b/\"", " xml:base=\"sub/\"");
    assert_eq!(
        source_base(&own)?.as_deref(),
        Some("http://example.org/b/sub/")
    );
    Ok(())
}

#[test]
fn parse_leaves_the_source_base_empty_without_a_base() -> Result<()> {
    assert_eq!(source_base(&atom("", ""))?, None);
    Ok(())
}
