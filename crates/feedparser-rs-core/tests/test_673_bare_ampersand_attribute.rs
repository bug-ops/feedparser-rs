//! #673: a bare `&` in an attribute value keeps the element and sets bozo.

use feedparser_rs::{ParsedFeed, Result, parse};

const URL: &str = "http://e.x/a.mp3?a=1&b=2";
const REASON: &str = "Bare ampersand in attribute value";

fn rss_item(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>T</title><item><title>A</title>{body}</item><item><title>B</title></item></channel></rss>"#
        )
        .as_bytes(),
    )
}

fn assert_recovered(feed: &ParsedFeed) {
    assert!(feed.bozo);
    assert_eq!(feed.bozo_exception.as_deref(), Some(REASON));
    assert_eq!(feed.entries.len(), 2);
}

#[test]
fn rss_enclosure_url_is_kept() -> Result<()> {
    let feed = rss_item(&format!(
        r#"<enclosure url="{URL}" length="1" type="audio/mpeg"/><link>http://l/?a=1&b=2</link>"#
    ))?;
    assert!(feed.bozo);
    let urls: Vec<&str> = feed.entries[0]
        .enclosures
        .iter()
        .map(|e| e.url.as_str())
        .collect();
    assert_eq!(urls, [URL]);
    assert_eq!(feed.entries.len(), 2);
    Ok(())
}

#[test]
fn media_content_and_thumbnail_urls_are_kept() -> Result<()> {
    let feed = rss_item(&format!(r#"<media:content url="{URL}"/>"#))?;
    assert_recovered(&feed);
    let content = feed.entries[0]
        .media_content
        .first()
        .map(|m| m.url.as_str());
    assert_eq!(content, Some(URL));

    let feed = rss_item(&format!(r#"<media:thumbnail url="{URL}"/>"#))?;
    assert_recovered(&feed);
    let thumbnail = feed.entries[0]
        .media_thumbnail
        .first()
        .map(|m| m.url.as_str());
    assert_eq!(thumbnail, Some(URL));
    Ok(())
}

#[test]
fn itunes_image_url_is_kept() -> Result<()> {
    let feed = rss_item(&format!(r#"<itunes:image href="{URL}"/>"#))?;
    assert_recovered(&feed);
    let image = feed.entries[0]
        .itunes
        .as_ref()
        .and_then(|i| i.image.as_ref())
        .map(feedparser_rs::Url::as_str);
    assert_eq!(image, Some(URL));
    Ok(())
}

#[test]
fn atom_link_with_bare_ampersand_sets_bozo() -> Result<()> {
    let xml = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><entry><title>A</title><link href="{URL}"/></entry></feed>"#
    );
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(feed.bozo_exception.as_deref(), Some(REASON));
    assert_eq!(feed.entries[0].link.as_deref(), Some(URL));
    Ok(())
}

#[test]
fn skipped_element_with_bare_ampersand_sets_bozo() -> Result<()> {
    let feed = rss_item(r#"<unknown u="a&b"/>"#)?;
    assert_recovered(&feed);
    Ok(())
}

#[test]
fn unresolved_entity_in_attribute_sets_bozo_and_keeps_it_literal() -> Result<()> {
    let feed = rss_item(r#"<enclosure url="http://e.x/&nope;" length="1" type="audio/mpeg"/>"#)?;
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Unresolvable entity in text")
    );
    let url = feed.entries[0].enclosures.first().map(|e| e.url.as_str());
    assert_eq!(url, Some("http://e.x/&nope;"));
    Ok(())
}

#[test]
fn escaped_ampersand_in_attribute_is_not_bozo() -> Result<()> {
    let feed = rss_item(
        r#"<enclosure url="http://e.x/a.mp3?a=1&amp;b=2" length="1" type="audio/mpeg"/>"#,
    )?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(feed.entries[0].enclosures[0].url.as_str(), URL);
    Ok(())
}
