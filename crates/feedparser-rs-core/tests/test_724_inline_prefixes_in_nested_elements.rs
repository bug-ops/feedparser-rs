//! #724: a prefix declared on a child of `media:*` or `itunes:category` is resolved in scope.

use feedparser_rs::{ParsedFeed, Result, parse};

const MEDIA: &str = "http://search.yahoo.com/mrss/";
const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";

fn item(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rss version=\"2.0\" xmlns:media=\"{MEDIA}\"><channel><item>{body}</item></channel></rss>"
        )
        .as_bytes(),
    )
}

fn content_urls(feed: &ParsedFeed) -> Vec<String> {
    feed.entries[0]
        .media_content
        .iter()
        .map(|c| c.url.to_string())
        .collect()
}

fn thumbnail_urls(feed: &ParsedFeed) -> Vec<String> {
    feed.entries[0]
        .media_thumbnail
        .iter()
        .map(|t| t.url.to_string())
        .collect()
}

#[test]
fn media_group_child_with_inline_prefix_is_read() -> Result<()> {
    let feed = item(&format!(
        "<media:group><m:content xmlns:m=\"{MEDIA}\" url=\"http://a/1.mp4\"/></media:group>"
    ))?;
    assert_eq!(content_urls(&feed), ["http://a/1.mp4"]);
    Ok(())
}

#[test]
fn media_group_thumbnail_with_inline_prefix_is_read() -> Result<()> {
    let feed = item(&format!(
        "<media:group><m:thumbnail xmlns:m=\"{MEDIA}\" url=\"http://a/t\"/></media:group>"
    ))?;
    assert_eq!(thumbnail_urls(&feed), ["http://a/t"]);
    Ok(())
}

#[test]
fn media_content_thumbnail_with_inline_prefix_is_read() -> Result<()> {
    let feed = item(&format!(
        "<media:content url=\"http://a/m\"><m:thumbnail xmlns:m=\"{MEDIA}\" url=\"http://a/t\"/></media:content>"
    ))?;
    assert_eq!(thumbnail_urls(&feed), ["http://a/t"]);
    Ok(())
}

#[test]
fn media_group_child_with_rebound_prefix_keeps_its_conventional_meaning() -> Result<()> {
    let feed = item(
        "<media:group><media:content xmlns:media=\"urn:other\" url=\"http://a/x\"/></media:group>",
    )?;
    assert_eq!(content_urls(&feed), ["http://a/x"]);
    Ok(())
}

#[test]
fn itunes_nested_category_with_inline_prefix_is_read() -> Result<()> {
    let feed = parse(
        format!(
            "<rss version=\"2.0\" xmlns:itunes=\"{ITUNES}\"><channel><itunes:category text=\"Tech\"><i:category xmlns:i=\"{ITUNES}\" text=\"Sub\"/></itunes:category></channel></rss>"
        )
        .as_bytes(),
    )?;
    let categories = feed.feed.itunes.as_ref().map(|i| &i.categories);
    let first = categories.and_then(|c| c.first());
    assert_eq!(first.map(|c| c.text.as_str()), Some("Tech"));
    assert_eq!(first.and_then(|c| c.subcategory.as_deref()), Some("Sub"));
    Ok(())
}
