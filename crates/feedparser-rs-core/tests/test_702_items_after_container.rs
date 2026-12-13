//! #702: items outside their container are read, and a well-formed document with
//! them stays clean.

use feedparser_rs::{Result, parse};

#[test]
fn parse_rss20_items_after_channel_end_stay_well_formed() -> Result<()> {
    let feed = parse(
        br#"<rss version="2.0"><channel><title>T</title></channel><item><title>A</title></item><item><title>B</title></item></rss>"#,
    )?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles, ["A", "B"]);
    Ok(())
}

#[test]
fn parse_atom_entries_after_feed_end_set_bozo() -> Result<()> {
    let feed = parse(
        br#"<feed xmlns="http://www.w3.org/2005/Atom"></feed><entry><title>A</title></entry>"#,
    )?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}

#[test]
fn parse_second_channel_keeps_its_items() -> Result<()> {
    let feed = parse(
        br#"<rss version="2.0"><channel><item><title>one</title></item></channel><channel><item><title>two</title></item></channel></rss>"#,
    )?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles, ["one", "two"]);
    Ok(())
}

#[test]
fn parse_channel_after_outside_items_keeps_every_item() -> Result<()> {
    for first in ["", "<item><title>a</title></item>"] {
        let xml = format!(
            "<rss version=\"2.0\"><channel><title>T</title>{first}</channel><item><title>A</title></item><channel><title>U</title><item><title>B</title></item></channel></rss>"
        );
        let feed = parse(xml.as_bytes())?;
        assert!(!feed.bozo, "{:?}", feed.bozo_exception);
        let titles: Vec<_> = feed
            .entries
            .iter()
            .filter_map(|e| e.title.as_deref())
            .collect();
        let expected: &[&str] = if first.is_empty() {
            &["A", "B"]
        } else {
            &["a", "A", "B"]
        };
        assert_eq!(titles, expected);
    }
    Ok(())
}

#[test]
fn parse_self_closing_channel_keeps_the_items_after_it() -> Result<()> {
    let feed = parse(
        br#"<rss version="2.0"><channel><title>T</title></channel><channel/><item><title>A</title></item></rss>"#,
    )?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles, ["A"]);
    Ok(())
}
