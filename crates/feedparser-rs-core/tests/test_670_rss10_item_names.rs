//! #670: RSS 1.0 item naming by namespace, and items after an unclosed `channel`.

use feedparser_rs::{ParsedFeed, Result, parse};

const HEAD: &str = r#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/""#;

fn rdf(root_attrs: &str, body: &str) -> Result<ParsedFeed> {
    parse(format!("{HEAD} {root_attrs}>{body}</rdf:RDF>").as_bytes())
}

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

#[test]
fn foreign_prefixed_item_inside_item_adds_no_entry_after_resync() -> Result<()> {
    let feed = rdf(
        r#"xmlns:x="urn:x""#,
        "<channel><title>T</title></channel><item><title>A</title><x:item><title>X</title></x:item><foo></item><item><title>B</title></item>",
    )?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn foreign_prefixed_item_is_not_an_entry() -> Result<()> {
    let feed = rdf(
        r#"xmlns:x="urn:x""#,
        "<channel><title>T</title></channel><x:item><title>X</title></x:item><item><title>A</title></item>",
    )?;
    assert_eq!(titles(&feed), ["A"]);
    Ok(())
}

#[test]
fn unclosed_channel_still_yields_items() -> Result<()> {
    let feed = rdf(
        "",
        "<channel><title>T</title><item><title>A</title></item><item><title>B</title></item>",
    )?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn item_prefixed_with_rss_namespace_is_an_entry() -> Result<()> {
    for uri in [
        "http://purl.org/rss/1.0/",
        "http://my.netscape.com/rdf/simple/0.9/",
    ] {
        let feed = rdf(
            &format!(r#"xmlns:p="{uri}""#),
            "<channel><title>T</title></channel><p:item><p:title>A</p:title></p:item>",
        )?;
        assert_eq!(feed.entries.len(), 1, "{uri}");
    }
    Ok(())
}

#[test]
fn item_with_prefix_declared_on_the_element_is_an_entry() -> Result<()> {
    let feed = rdf(
        "",
        r#"<channel><title>T</title></channel><p:item xmlns:p="http://purl.org/rss/1.0/"><title>A</title></p:item>"#,
    )?;
    assert_eq!(titles(&feed), ["A"]);
    Ok(())
}
