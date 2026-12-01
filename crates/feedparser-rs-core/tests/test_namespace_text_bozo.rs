//! Unresolvable entities in namespace text fields set bozo, and Atom Media RSS
//! tag elements are read.

use feedparser_rs::{Result, parse};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:media="http://search.yahoo.com/mrss/""#;

fn rss20(item: &str) -> String {
    format!(r#"<rss version="2.0" {NS}><channel><item>{item}</item></channel></rss>"#)
}

fn atom(item: &str) -> String {
    format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}><entry>{item}</entry></feed>"#)
}

fn rss10(item: &str) -> String {
    format!(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" {NS}><item>{item}</item></rdf:RDF>"#
    )
}

fn assert_bozo(data: &str) -> Result<()> {
    assert!(parse(data.as_bytes())?.bozo, "{data}");
    Ok(())
}

#[test]
fn test_unknown_entity_in_dc_and_content_text_sets_bozo() -> Result<()> {
    for build in [rss20, atom, rss10] {
        assert_bozo(&build("<dc:subject>&nosuch;</dc:subject>"))?;
        assert_bozo(&build("<content:encoded>&nosuch;</content:encoded>"))?;
    }
    Ok(())
}

#[test]
fn test_unknown_entity_in_atom_media_text_sets_bozo() -> Result<()> {
    assert_bozo(&atom("<media:keywords>&nosuch;</media:keywords>"))?;
    assert_bozo(&atom("<media:category>&nosuch;</media:category>"))
}

#[test]
fn test_atom_media_keywords_and_category_become_tags() -> Result<()> {
    let data = atom(
        "<media:keywords>a, b</media:keywords><media:category></media:category>\
<media:category>c</media:category>",
    );
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    let entry = &feed.entries[0];
    let terms: Vec<_> = entry.tags.iter().map(|t| t.term.as_str()).collect();
    assert_eq!(terms, ["a", "b", "c"]);
    assert_eq!(entry.media_keywords.as_deref(), Some("a, b"));
    Ok(())
}

#[test]
fn test_unknown_entity_in_rss_item_extension_text_sets_bozo() -> Result<()> {
    for element in [
        "geo:lat",
        "georss:point",
        "slash:comments",
        "wfw:commentRss",
        "thr:total",
    ] {
        assert_bozo(&rss20(&format!("<{element}>&nosuch;</{element}>")))?;
    }
    Ok(())
}

#[test]
fn test_unknown_entity_in_rss_item_georss_where_sets_bozo() -> Result<()> {
    assert_bozo(
        r#"<rss version="2.0" xmlns:georss="http://www.georss.org/georss" xmlns:gml="http://www.opengis.net/gml"><channel><item>
<georss:where><gml:Point><gml:pos>&nosuch;</gml:pos></gml:Point></georss:where></item></channel></rss>"#,
    )
}
