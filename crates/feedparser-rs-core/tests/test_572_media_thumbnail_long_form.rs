//! #572: a non-self-closed `media:thumbnail` nested in `media:content` is collected.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::item;
use feedparser_rs::{FeedError, Result};

#[test]
fn long_form_thumbnail_nested_in_media_content_is_collected() -> Result<()> {
    let feed = item(
        r#"<media:content url="http://e/v.mp4"><media:thumbnail url="http://e/t.jpg" width="10"></media:thumbnail></media:content>"#,
    )?;
    assert!(!feed.bozo);
    let entry = feed
        .entries
        .first()
        .ok_or_else(|| FeedError::Unknown("entry missing".into()))?;
    assert_eq!(entry.media_thumbnail.len(), 1);
    assert_eq!(entry.media_thumbnail[0].url, "http://e/t.jpg");
    Ok(())
}
