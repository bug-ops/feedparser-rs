//! #685: items are recovered from a feed that is both damaged and truncated.

use feedparser_rs::{Result, parse};

fn assert_titles(xml: &str, expected: &[&str]) -> Result<()> {
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles, expected);
    Ok(())
}

#[test]
fn parse_unclosed_element_in_truncated_feed_keeps_all_items() -> Result<()> {
    assert_titles(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>T</title><item><title>One</title></item><item><title>Two</title><foo><bar><item><title>Three</title></item><item><title>Four</title></item>",
        &["One", "Two", "Three", "Four"],
    )
}

#[test]
fn parse_unclosed_cdata_in_truncated_feed_keeps_later_items() -> Result<()> {
    assert_titles(
        "<rss version=\"2.0\"><channel><title>T</title>\n<item><title>A</title><description><![CDATA[ unclosed\n<item><title>Four</title></item>\n<item><title>Five</title></item>\n",
        &["A", "Four", "Five"],
    )
}
