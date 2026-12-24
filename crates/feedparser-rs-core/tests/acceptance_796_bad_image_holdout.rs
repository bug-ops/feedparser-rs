//! Holdout acceptance tests for #796.

use feedparser_rs::{Result, parse};

#[test]
fn parse_keeps_good_images_over_a_later_data_url() -> Result<()> {
    let good = "https://example.com/g.png";
    let tags =
        format!("<itunes:image href=\"{good}\"/><itunes:image href=\"data:image/png;base64,AA\"/>");
    let feed = parse(
        format!(
            "<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">\
             <channel><image><url>https://example.com/a.png</url></image>{tags}\
             <item>{tags}</item></channel></rss>"
        )
        .as_bytes(),
    )?;
    let itunes = feed.feed.itunes.as_ref().and_then(|i| i.image.as_deref());
    assert_eq!(itunes, Some(good));
    let image = feed.feed.image.as_ref().map(|i| i.url.as_str());
    assert_eq!(image, Some(good));
    let entry = feed.entries[0].itunes.as_ref();
    assert_eq!(entry.and_then(|i| i.image.as_deref()), Some(good));
    Ok(())
}
