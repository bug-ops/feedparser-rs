//! Acceptance tests for #796: an `itunes:image` with a disallowed scheme does not replace a
//! good image URL.

use feedparser_rs::{ParsedFeed, Result, parse};

const GOOD: &str = "https://example.com/a.png";
const BAD_ITUNES: &str = "<itunes:image href=\"javascript:x\"/>";
const GOOD_ITUNES: &str = "<itunes:image href=\"https://example.com/a.png\"/>";

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">\
             <channel><title>t</title>{channel}</channel></rss>"
        )
        .as_bytes(),
    )
}

fn image_url(feed: &ParsedFeed) -> Option<&str> {
    feed.feed.image.as_ref().map(|i| i.url.as_str())
}

#[test]
fn parse_keeps_a_good_channel_image_in_either_element_order() -> Result<()> {
    let image = format!("<image><url>{GOOD}</url></image>");
    for channel in [
        format!("{image}{BAD_ITUNES}"),
        format!("{BAD_ITUNES}{image}"),
    ] {
        let feed = rss(&channel)?;
        assert_eq!(image_url(&feed), Some(GOOD), "{channel}");
        let itunes = feed.feed.itunes.as_ref().and_then(|i| i.image.as_deref());
        assert_eq!(itunes, Some(""), "{channel}");
    }
    Ok(())
}

#[test]
fn parse_keeps_the_title_and_description_base_of_a_kept_image() -> Result<()> {
    let feed = rss(&format!(
        "<image xml:base=\"http://img.org/\"><url>{GOOD}</url><title>T</title>\
         <description>&lt;a href=\"p\"&gt;d&lt;/a&gt;</description></image>{BAD_ITUNES}"
    ))?;
    let image = feed.feed.image.as_ref();
    assert_eq!(image.and_then(|i| i.title.as_deref()), Some("T"));
    let description = image
        .and_then(|i| i.description.as_deref())
        .unwrap_or_default();
    assert!(description.contains("http://img.org/p"), "{description}");
    Ok(())
}

#[test]
fn parse_keeps_a_good_feed_itunes_image_over_a_later_bad_one() -> Result<()> {
    let feed = rss(&format!("{GOOD_ITUNES}{BAD_ITUNES}"))?;
    let itunes = feed.feed.itunes.as_ref().and_then(|i| i.image.as_deref());
    assert_eq!(itunes, Some(GOOD));
    assert_eq!(image_url(&feed), Some(GOOD));
    Ok(())
}

#[test]
fn parse_keeps_a_good_item_itunes_image_over_a_later_bad_one() -> Result<()> {
    let feed = rss(&format!("<item>{GOOD_ITUNES}{BAD_ITUNES}</item>"))?;
    let entry = &feed.entries[0];
    let itunes = entry.itunes.as_ref().and_then(|i| i.image.as_deref());
    assert_eq!(itunes, Some(GOOD));
    assert_eq!(entry.image.as_ref().map(|i| i.url.as_str()), Some(GOOD));
    Ok(())
}

#[test]
fn parse_still_replaces_a_bad_itunes_image_with_a_later_good_one() -> Result<()> {
    // Regression guard.
    let feed = rss(&format!("{BAD_ITUNES}{GOOD_ITUNES}"))?;
    assert_eq!(image_url(&feed), Some(GOOD));
    Ok(())
}

#[test]
fn parse_gives_a_blank_image_for_a_lone_bad_itunes_image() -> Result<()> {
    // Regression guard: the output of 41d5815.
    let feed = rss(&format!("{BAD_ITUNES}<item>{BAD_ITUNES}</item>"))?;
    assert_eq!(image_url(&feed), Some(""));
    let itunes = feed.feed.itunes.as_ref().and_then(|i| i.image.as_deref());
    assert_eq!(itunes, Some(""));
    let entry = &feed.entries[0];
    assert_eq!(entry.image.as_ref().map(|i| i.url.as_str()), Some(""));
    let itunes = entry.itunes.as_ref().and_then(|i| i.image.as_deref());
    assert_eq!(itunes, Some(""));
    Ok(())
}
