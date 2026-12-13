//! #699: a `+HH:MM` offset after a space is accepted.

use feedparser_rs::{Result, parse};

#[test]
fn parse_pub_date_with_colon_offset_is_converted_to_utc() -> Result<()> {
    for raw in [
        "Mon, 06 Sep 2021 12:00:00 +03:00",
        "2021-09-06 12:00:00 +03:00",
    ] {
        let xml = format!(
            "<rss version=\"2.0\"><channel><item><pubDate>{raw}</pubDate></item></channel></rss>"
        );
        let feed = parse(xml.as_bytes())?;
        let e = &feed.entries[0];
        let parsed = e.published.map(|t| t.to_string());
        assert_eq!(parsed.as_deref(), Some("2021-09-06T09:00:00Z"), "{raw}");
        assert_eq!(e.published_str.as_deref(), Some(raw));
    }
    Ok(())
}
