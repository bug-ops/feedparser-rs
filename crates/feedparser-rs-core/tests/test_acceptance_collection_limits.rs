//! Acceptance tests for per-collection limits (#554) and entry preallocation (#574).

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

fn capped() -> ParserLimits {
    ParserLimits::default()
        .with_max_authors(1)
        .with_max_contributors(1)
        .with_max_tags(1)
        .with_max_content_blocks(1)
        .with_max_enclosures(1)
        .with_max_links_per_feed(1)
        .with_max_links_per_entry(1)
}

fn parse_capped(data: &str) -> Result<ParsedFeed> {
    let feed = parse_with_limits(data.as_bytes(), capped())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(feed)
}

const DC_FEED: &str = "<dc:creator>a</dc:creator><dc:creator>b</dc:creator><dc:creator>c</dc:creator>\
<dc:subject>x</dc:subject><dc:subject>y</dc:subject><dc:subject>z</dc:subject>\
<dc:contributor>d</dc:contributor><dc:contributor>e</dc:contributor>";

const ENCODED: &str = "<content:encoded>one</content:encoded><content:encoded>two</content:encoded>\
<content:encoded>three</content:encoded>";

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:media="http://search.yahoo.com/mrss/""#;

fn assert_dc_capped(feed: &ParsedFeed) {
    let meta = &feed.feed;
    assert_eq!(meta.authors.len(), 1, "feed authors");
    assert_eq!(meta.tags.len(), 1, "feed tags");
    assert_eq!(meta.contributors.len(), 1, "feed contributors");
    assert_eq!(feed.entries.len(), 1);
    let entry = &feed.entries[0];
    assert_eq!(entry.authors.len(), 1, "entry authors");
    assert_eq!(entry.tags.len(), 1, "entry tags");
    assert_eq!(entry.dc_subject.len(), 1, "entry dc_subject");
    assert_eq!(entry.contributors.len(), 1, "entry contributors");
    assert_eq!(entry.content.len(), 1, "entry content");
}

#[test]
fn test_rss20_namespace_collections_respect_limits() -> Result<()> {
    let feed = parse_capped(&format!(
        r#"<rss version="2.0" {NS}><channel>{DC_FEED}<item>{DC_FEED}{ENCODED}</item></channel></rss>"#
    ))?;
    assert_dc_capped(&feed);
    Ok(())
}

#[test]
fn test_atom_namespace_collections_respect_limits() -> Result<()> {
    let feed = parse_capped(&format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}>{DC_FEED}<entry>{DC_FEED}{ENCODED}</entry></feed>"#
    ))?;
    assert_dc_capped(&feed);
    Ok(())
}

#[test]
fn test_rss10_namespace_collections_respect_limits() -> Result<()> {
    let feed = parse_capped(&format!(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" {NS}>
<channel><title>T</title>{DC_FEED}</channel><item>{DC_FEED}{ENCODED}</item></rdf:RDF>"#
    ))?;
    assert_dc_capped(&feed);
    Ok(())
}

#[test]
fn test_media_rss_tags_respect_max_tags() -> Result<()> {
    let feed = parse_capped(&format!(
        r#"<rss version="2.0" {NS}><channel><item>
<media:keywords>a, b, c</media:keywords><media:category>d</media:category></item></channel></rss>"#
    ))?;
    assert_eq!(feed.entries[0].tags.len(), 1);
    assert_eq!(feed.entries[0].tags[0].term, "a");
    Ok(())
}

#[test]
fn test_atom_source_links_respect_max_links_per_entry() -> Result<()> {
    let feed = parse_capped(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><source>
<link href="http://a.example/1"/><link href="http://a.example/2"/><link href="http://a.example/3"/>
</source></entry></feed>"#,
    )?;
    let source = feed.entries[0].source.as_ref();
    assert_eq!(source.map(|s| s.links.len()), Some(1));
    Ok(())
}

const JSON_FEED: &str = r#"{
"version": "https://jsonfeed.org/version/1.1",
"title": "t",
"home_page_url": "http://a.example/",
"feed_url": "http://a.example/feed.json",
"hubs": [{"type": "WebSub", "url": "http://a.example/hub"}],
"authors": [{"name": "a"}, {"name": "b"}, {"name": "c"}],
"items": [{
  "id": "1",
  "url": "http://a.example/1",
  "external_url": "http://b.example/1",
  "content_html": "<p>x</p>",
  "content_text": "x",
  "authors": [{"name": "a"}, {"name": "b"}, {"name": "c"}],
  "tags": ["a", "b", "c", "d"],
  "attachments": [
    {"url": "http://a.example/1.mp3", "mime_type": "audio/mpeg"},
    {"url": "http://a.example/2.mp3", "mime_type": "audio/mpeg"},
    {"url": "http://a.example/3.mp3", "mime_type": "audio/mpeg"}
  ]
}]
}"#;

#[test]
fn test_json_feed_collections_respect_their_own_limits() -> Result<()> {
    let feed = parse_capped(JSON_FEED)?;
    assert_eq!(feed.feed.authors.len(), 1, "feed authors");
    assert_eq!(feed.feed.links.len(), 1, "feed links");
    let entry = &feed.entries[0];
    assert_eq!(entry.authors.len(), 1, "entry authors");
    assert_eq!(entry.tags.len(), 1, "entry tags");
    assert_eq!(entry.links.len(), 1, "entry links");
    assert_eq!(entry.content.len(), 1, "entry content");
    assert_eq!(entry.enclosures.len(), 1, "entry enclosures");
    Ok(())
}

// ── #574: no preallocation for max_entries ──────────────────────────────────

fn assert_small_capacity(data: &str) -> Result<()> {
    let feed = parse(data.as_bytes())?;
    assert_eq!(feed.entries.len(), 5, "{data}");
    assert!(
        feed.entries.capacity() < 100,
        "capacity {} for 5 entries: {data}",
        feed.entries.capacity()
    );
    Ok(())
}

#[test]
fn test_rss20_entry_capacity_follows_entry_count() -> Result<()> {
    assert_small_capacity(&format!(
        r#"<rss version="2.0"><channel>{}</channel></rss>"#,
        "<item><title>a</title></item>".repeat(5)
    ))
}

#[test]
fn test_atom_entry_capacity_follows_entry_count() -> Result<()> {
    assert_small_capacity(&format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom">{}</feed>"#,
        "<entry><title>a</title></entry>".repeat(5)
    ))
}

#[test]
fn test_rss10_entry_capacity_follows_entry_count() -> Result<()> {
    assert_small_capacity(&format!(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">{}</rdf:RDF>"#,
        "<item><title>a</title></item>".repeat(5)
    ))
}

#[test]
fn test_json_entry_capacity_follows_entry_count() -> Result<()> {
    let items = [r#"{"id":"1"}"#; 5].join(",");
    assert_small_capacity(&format!(
        r#"{{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{items}]}}"#
    ))
}
