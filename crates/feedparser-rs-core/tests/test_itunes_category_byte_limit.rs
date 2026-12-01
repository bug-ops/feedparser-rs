//! The RSS `itunes:category` subcategory obeys the byte-based attribute limit (#618).

use feedparser_rs::{ParserLimits, Result, parse_with_limits};

#[test]
fn subcategory_respects_the_byte_limit() -> Result<()> {
    let limits = ParserLimits {
        max_attribute_length: 5,
        ..ParserLimits::default()
    };
    for child in [
        r#"<itunes:category text="ééééé"/>"#,
        r#"<itunes:category text="ééééé"></itunes:category>"#,
    ] {
        let data = format!(
            r#"<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><itunes:category text="ééééé">{child}</itunes:category></channel></rss>"#
        );

        let feed = parse_with_limits(data.as_bytes(), limits)?;

        let itunes = feed.feed.itunes.unwrap_or_default();
        assert_eq!(itunes.categories[0].text, "éé", "{child}");
        assert_eq!(
            itunes.categories[0].subcategory.as_deref(),
            Some("éé"),
            "{child}"
        );
    }
    Ok(())
}
