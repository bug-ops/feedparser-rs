//! Dublin Core and iTunes text without markup is returned unescaped (#694).

use feedparser_rs::{Result, TextType, parse};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd""#;

#[test]
fn parse_dc_and_itunes_text_is_not_entity_escaped() -> Result<()> {
    let text = "<dc:title>R&amp;D</dc:title><dc:rights>R&amp;D</dc:rights><itunes:title>R&amp;D</itunes:title><itunes:subtitle>R&amp;D</itunes:subtitle><itunes:summary>R&amp;D</itunes:summary>";
    let xml = format!("<rss version=\"2.0\" {NS}><channel><item>{text}</item></channel></rss>");
    let e = &parse(xml.as_bytes())?.entries[0];
    for value in [&e.title, &e.rights, &e.dc_rights, &e.subtitle, &e.summary] {
        assert_eq!(value.as_deref(), Some("R&D"));
    }
    assert_eq!(
        e.rights_detail.as_ref().map(|d| d.content_type),
        Some(TextType::Text)
    );
    let itunes = e.itunes.as_ref().expect("itunes");
    for value in [&itunes.title, &itunes.subtitle, &itunes.summary] {
        assert_eq!(value.as_deref(), Some("R&D"));
    }
    Ok(())
}

#[test]
fn parse_dc_fallback_markup_stays_sanitized() -> Result<()> {
    let xml = format!(
        "<rss version=\"2.0\" {NS}><channel><dc:title>&lt;b&gt;x&lt;/b&gt;&lt;script&gt;a()&lt;/script&gt;</dc:title></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?.feed;
    assert_eq!(feed.title.as_deref(), Some("<b>x</b>"));
    Ok(())
}

#[test]
fn parse_media_text_is_not_entity_escaped() -> Result<()> {
    let xml = "<rss version=\"2.0\" xmlns:media=\"http://search.yahoo.com/mrss/\"><channel><item><media:title>R&amp;D</media:title><media:description>R&amp;D</media:description></item></channel></rss>";
    let e = &parse(xml.as_bytes())?.entries[0];
    for value in [&e.title, &e.summary, &e.media_title, &e.media_description] {
        assert_eq!(value.as_deref(), Some("R&D"));
    }
    for detail in [&e.title_detail, &e.summary_detail] {
        assert_eq!(
            detail.as_ref().map(|d| d.content_type),
            Some(TextType::Text)
        );
    }
    Ok(())
}
