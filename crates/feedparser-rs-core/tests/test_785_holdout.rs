//! Holdout tests for #785: behaviour of the shared image reader.

use feedparser_rs::{Result, parse};

#[test]
fn parse_ignores_bad_rss_image_sizes_and_unknown_children() -> Result<()> {
    let xml = "<rss version=\"2.0\"><channel><image><foo><url>no</url></foo>\
        <url>http://e.org/i.png</url><width>wide</width><height>7</height></image>\
        <item><title>a</title></item></channel></rss>";
    let feed = parse(xml.as_bytes())?;
    let image = feed.feed.image.as_ref();
    assert_eq!(
        image.map(|i| (i.url.as_str(), i.width, i.height)),
        Some(("http://e.org/i.png", None, Some(7)))
    );
    assert_eq!(feed.entries.len(), 1);
    assert!(!feed.bozo);
    Ok(())
}
