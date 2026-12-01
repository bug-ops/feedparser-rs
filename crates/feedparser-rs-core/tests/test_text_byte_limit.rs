//! `max_text_length` and `max_attribute_length` are byte limits (#618).

use feedparser_rs::{ParserLimits, Result, parse_with_limits, util::text::truncate_to_length};

#[test]
fn test_truncation_cuts_at_a_char_boundary_within_the_byte_limit() {
    assert_eq!(truncate_to_length("ééééé", 4), "éé");
    assert_eq!(truncate_to_length("ééééé", 5), "éé");
    assert_eq!(truncate_to_length("a€", 3), "a");
    assert_eq!(truncate_to_length("é", 1), "");
}

#[test]
fn test_json_feed_title_respects_the_byte_limit() -> Result<()> {
    let limits = ParserLimits {
        max_text_length: 4,
        ..ParserLimits::default()
    };
    let data = r#"{"version":"https://jsonfeed.org/version/1.1","title":"ééééé"}"#;

    let feed = parse_with_limits(data.as_bytes(), limits)?;

    assert_eq!(feed.feed.title.as_deref(), Some("éé"));
    Ok(())
}

#[test]
fn test_attribute_values_respect_the_byte_limit() -> Result<()> {
    let limits = ParserLimits {
        max_attribute_length: 5,
        ..ParserLimits::default()
    };
    let data = r#"<rss version="2.0"><channel><item>
        <enclosure url="ééééé" type="ééééé" length="1"/>
    </item></channel></rss>"#;

    let feed = parse_with_limits(data.as_bytes(), limits)?;

    let enclosure = &feed.entries[0].enclosures[0];
    assert_eq!(&*enclosure.url, "éé");
    assert_eq!(enclosure.enclosure_type.as_deref(), Some("éé"));
    Ok(())
}
