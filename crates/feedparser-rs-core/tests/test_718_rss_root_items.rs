//! #718: RSS items directly under `<rss>` are read.

use feedparser_rs::{FeedVersion, ParseOptions, ParserLimits, Result, parse, parse_with_options};

#[test]
fn rss_root_item_is_read_without_bozo() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"><item><title>A</title></item></rss>")?;
    assert_eq!(feed.version, FeedVersion::Rss20);
    assert_eq!(feed.entries.len(), 1);
    assert_eq!(feed.entries[0].title.as_deref(), Some("A"));
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn rss_root_empty_item_is_an_entry() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"><item/></rss>")?;
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}

#[test]
fn rss_root_item_beside_a_channel_is_read() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><title>T</title><item><title>A</title></item></channel><item><title>B</title></item></rss>",
    )?;
    let titles: Vec<_> = feed.entries.iter().map(|e| e.title.as_deref()).collect();
    assert_eq!(titles, [Some("A"), Some("B")]);
    Ok(())
}

#[test]
fn rss_root_items_respect_max_entries() -> Result<()> {
    let options = ParseOptions::default().with_limits(ParserLimits::default().with_max_entries(1));
    let feed = parse_with_options(
        b"<rss version=\"2.0\"><item><title>A</title></item><item><title>B</title></item></rss>",
        &options,
    )?;
    assert_eq!(feed.entries.len(), 1);
    assert!(feed.bozo);
    Ok(())
}

#[test]
fn rss_truncated_root_item_is_kept_and_bozo() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"><item><title>A</title>")?;
    assert_eq!(feed.entries.len(), 1);
    assert!(feed.bozo);
    Ok(())
}

#[test]
fn rss_empty_document_without_channel_is_not_bozo() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"></rss>")?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(())
}

// Pins behaviour that must not change.
#[test]
fn rss_truncated_root_without_channel_stays_bozo() -> Result<()> {
    assert!(parse(b"<rss version=\"2.0\">")?.bozo);
    Ok(())
}

// Pins behaviour that must not change.
#[test]
fn rss_deeper_item_outside_a_channel_is_ignored() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"><x><item><title>A</title></item></x></rss>")?;
    assert!(feed.entries.is_empty());
    Ok(())
}
