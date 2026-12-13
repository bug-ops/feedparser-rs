//! #672: a JSON Feed without a known `version` is routed by its shape.

use feedparser_rs::{FeedVersion, Result, detect_format, parse};

const UNRECOGNIZED: &str = "Feed format not recognized";

#[test]
fn truncated_document_without_version_keeps_data() -> Result<()> {
    let feed = parse(br#"{"title":"Feed","items":[{"id":"a"},{"id":"b"}"#)?;
    assert!(feed.bozo);
    assert_eq!(feed.version, FeedVersion::Unknown);
    assert_eq!(feed.feed.title.as_deref(), Some("Feed"));
    assert_eq!(feed.entries.len(), 2);
    Ok(())
}

#[test]
fn shaped_documents_without_version_report_the_missing_field() -> Result<()> {
    for data in [
        r#"{"feed_url":"u"}"#,
        r#"{"title":"Feed","items":[{"id":"a"}]}"#,
        r#"{"home_page_url":"u","items":[]}"#,
    ] {
        let feed = parse(data.as_bytes())?;
        assert!(feed.bozo, "{data}");
        assert_eq!(
            feed.bozo_exception.as_deref(),
            Some("Missing version field"),
            "{data}"
        );
        assert_eq!(feed.version, FeedVersion::Unknown, "{data}");
    }
    Ok(())
}

#[test]
fn unknown_version_with_shape_is_reported_as_unknown_version() -> Result<()> {
    let feed = parse(br#"{"version":"urn:other","title":"Feed","items":[{"id":"a"}]}"#)?;
    assert!(feed.bozo);
    let message = feed.bozo_exception.as_deref().unwrap_or_default();
    assert!(
        message.starts_with("Unknown JSON Feed version"),
        "{message}"
    );
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}

#[test]
fn other_json_stays_unrecognized() -> Result<()> {
    for data in [
        r#"{"items":[]}"#,
        r#"{"items":[{"#,
        r#"{"title":"x"}"#,
        r#"{"home_page_url":"u"}"#,
        r#"{"data":{"feed_url":"u","items":[],"title":"t"}}"#,
    ] {
        let feed = parse(data.as_bytes())?;
        assert_eq!(feed.bozo_exception.as_deref(), Some(UNRECOGNIZED), "{data}");
        assert!(feed.entries.is_empty(), "{data}");
    }
    Ok(())
}

#[test]
fn detect_format_stays_unknown_without_a_known_version() {
    for data in [
        r#"{"feed_url":"u"}"#,
        r#"{"title":"t","items":[]}"#,
        r#"{"items":[]}"#,
    ] {
        assert_eq!(
            detect_format(data.as_bytes()),
            FeedVersion::Unknown,
            "{data}"
        );
    }
}
