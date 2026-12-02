//! #650: an XML error inside a skipped element is recovered from and reported as bozo.

use feedparser_rs::{Result, parse};

#[test]
fn xml_error_inside_a_skipped_channel_element_sets_bozo_and_keeps_the_rest() -> Result<()> {
    let xml = br#"<rss version="2.0"><channel>
<title>Feed</title>
<x:unknown xmlns:x="urn:x"><inner>bad & here</inner></x:unknown>
<item><title>Item</title></item>
</channel></rss>"#;
    let feed = parse(xml)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("Feed"));
    Ok(())
}

#[test]
fn truncated_input_inside_a_skipped_element_keeps_earlier_data() -> Result<()> {
    let xml =
        br#"<rss version="2.0"><channel><title>Feed</title><x:unknown xmlns:x="urn:x"><inner>"#;
    let feed = parse(xml)?;
    assert_eq!(feed.feed.title.as_deref(), Some("Feed"));
    Ok(())
}
