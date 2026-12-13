//! #635: `Entry::image` from an item or entry `itunes:image` and from a JSON Feed item `image`.
//! Fails to compile until `Entry::image` exists (W0).

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{entry, item};
use feedparser_rs::{Result, parse};

#[test]
fn rss_item_itunes_image_sets_entry_image() -> Result<()> {
    let feed = item(r#"<itunes:image href="https://example.com/e.png"/>"#)?;
    let image = feed.entries[0].image.as_ref();
    assert_eq!(
        image.map(|i| &*i.url),
        Some("https://example.com/e.png"),
        "image: {image:?}"
    );
    assert!(image.is_some_and(|i| i.title.is_none() && i.width.is_none()));
    Ok(())
}

#[test]
fn atom_entry_itunes_image_sets_entry_image() -> Result<()> {
    let feed = entry(r#"<itunes:image href="https://example.com/e.png"/><id>i</id>"#)?;
    assert_eq!(
        feed.entries[0].image.as_ref().map(|i| &*i.url),
        Some("https://example.com/e.png")
    );
    Ok(())
}

#[test]
fn itunes_image_href_is_trimmed() -> Result<()> {
    let feed = item(r#"<itunes:image href="  https://example.com/e.png  "/>"#)?;
    assert_eq!(
        feed.entries[0].image.as_ref().map(|i| &*i.url),
        Some("https://example.com/e.png")
    );
    Ok(())
}

#[test]
fn blank_or_missing_itunes_image_href_leaves_entry_image_unset() -> Result<()> {
    for body in [
        r#"<itunes:image href="   "/>"#,
        r#"<itunes:image href=""/>"#,
        "<itunes:image/>",
        "<title>t</title>",
    ] {
        assert!(item(body)?.entries[0].image.is_none(), "{body}");
        assert!(entry(body)?.entries[0].image.is_none(), "{body}");
    }
    Ok(())
}

#[test]
fn json_feed_item_image_sets_entry_image() -> Result<()> {
    let feed = parse(
        br#"{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{"id":"1","image":"https://example.com/i.png"}]}"#,
    )?;
    assert_eq!(
        feed.entries[0].image.as_ref().map(|i| &*i.url),
        Some("https://example.com/i.png")
    );
    Ok(())
}

#[test]
fn json_feed_empty_item_image_leaves_entry_image_unset() -> Result<()> {
    let feed = parse(
        br#"{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{"id":"1","image":""}]}"#,
    )?;
    assert!(feed.entries[0].image.is_none());
    Ok(())
}
