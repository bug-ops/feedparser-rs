//! Regressions found after #639/#641: unclosed elements beyond the nesting cap and a blank
//! `itunes:image` after a valid one.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{atom, entry, item, rss};
use feedparser_rs::{ParsedFeed, Result, parse};

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or(""))
        .collect()
}

fn feed_with_unclosed_br(count: usize) -> String {
    format!(
        "<rss version=\"2.0\"><channel><item><title>a</title><description>x{}</description></item><item><title>b</title></item></channel></rss>",
        "<br>".repeat(count)
    )
}

#[test]
fn unclosed_elements_around_and_beyond_the_cap_keep_later_items() -> Result<()> {
    for count in [1, 90, 95, 96, 97, 99, 100, 101, 150, 1000] {
        let feed = parse(feed_with_unclosed_br(count).as_bytes())?;
        assert!(feed.bozo, "{count}");
        assert_eq!(titles(&feed), ["a", "b"], "{count}");
    }
    Ok(())
}

#[test]
fn blank_itunes_image_keeps_the_earlier_item_image() -> Result<()> {
    let body = r#"<itunes:image href="http://example.com/a.png"/><itunes:image href=""/><itunes:image href="  "/>"#;
    for feed in [item(body)?, entry(body)?] {
        let entry = &feed.entries[0];
        assert_eq!(
            entry.image.as_ref().map(|i| &*i.url),
            Some("http://example.com/a.png")
        );
        assert_eq!(
            entry.itunes.as_ref().and_then(|i| i.image.as_deref()),
            Some("http://example.com/a.png")
        );
    }
    Ok(())
}

#[test]
fn blank_itunes_image_keeps_the_earlier_feed_image() -> Result<()> {
    let body = r#"<itunes:image href="http://example.com/a.png"/><itunes:image href=""/>"#;
    for feed in [rss(body)?, atom(body)?] {
        assert_eq!(
            feed.feed.itunes.as_ref().and_then(|i| i.image.as_deref()),
            Some("http://example.com/a.png")
        );
        assert_eq!(
            feed.feed.image.as_ref().map(|i| &*i.url),
            Some("http://example.com/a.png")
        );
    }
    Ok(())
}

#[test]
fn json_feed_item_image_is_trimmed() -> Result<()> {
    let feed = parse(
        br#"{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{"id":"1","image":"  https://example.com/i.png "},{"id":"2","image":"   "}]}"#,
    )?;
    assert_eq!(
        feed.entries[0].image.as_ref().map(|i| &*i.url),
        Some("https://example.com/i.png")
    );
    assert!(feed.entries[1].image.is_none());
    Ok(())
}
