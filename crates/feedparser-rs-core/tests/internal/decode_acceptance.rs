//! Acceptance tests for #541: the HTTP `Content-Type` hint takes part in decoding.
//!
//! The only public caller of the hint is `parse_url`, which cannot reach a local
//! server (SSRF checks, no proxy), so these run against the crate-private seam.
//! Included from `src/parser/mod.rs` with `#[path]`; not an integration target.

use super::parse_with_content_type;
use crate::util::encoding::{DecodeOutcome, decode_document};
use crate::{ParseOptions, ParsedFeed, Result};
use std::assert_matches;

const KOI8_PRIVET: &[u8] = b"\xF0\xD2\xC9\xD7\xC5\xD4";

fn rss(declared: Option<&str>, title: &[u8]) -> Vec<u8> {
    let declaration = declared.map_or_else(String::new, |label| {
        format!("<?xml version=\"1.0\" encoding=\"{label}\"?>")
    });
    [
        declaration.as_bytes(),
        b"<rss version=\"2.0\"><channel><title>",
        title,
        b"</title></channel></rss>",
    ]
    .concat()
}

fn parse_with(data: &[u8], content_type: &str) -> Result<ParsedFeed> {
    parse_with_content_type(data, Some(content_type), &ParseOptions::default())
}

fn assert_parsed(
    data: &[u8],
    content_type: &str,
    title: &str,
    encoding: &str,
    bozo: bool,
) -> Result<()> {
    let feed = parse_with(data, content_type)?;
    assert_eq!(feed.feed.title.as_deref(), Some(title), "{content_type}");
    assert_eq!(feed.encoding, encoding, "{content_type}");
    assert_eq!(feed.bozo, bozo, "{content_type}: {:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn test_parse_with_content_type_charset_decodes_body() -> Result<()> {
    assert_parsed(
        &rss(None, KOI8_PRIVET),
        "application/rss+xml; charset=koi8-r",
        "Привет",
        "koi8-r",
        false,
    )
}

#[test]
fn test_parse_with_content_type_charset_beats_xml_declaration() -> Result<()> {
    assert_parsed(
        &rss(Some("utf-8"), KOI8_PRIVET),
        "text/xml; Charset='KOI8-R'",
        "Привет",
        "koi8-r",
        false,
    )
}

#[test]
fn test_parse_with_content_type_bom_beats_charset() -> Result<()> {
    let data = [b"\xEF\xBB\xBF".as_slice(), &rss(None, "héllo".as_bytes())].concat();
    assert_parsed(&data, "text/xml; charset=koi8-r", "héllo", "utf-8", false)
}

#[test]
fn test_parse_with_content_type_unusable_label_uses_xml_declaration() -> Result<()> {
    let data = rss(Some("koi8-r"), KOI8_PRIVET);
    for content_type in [
        "text/xml",
        "text/xml; charset=no-such-label",
        "text/xml; charset=iso-2022-kr",
        "text/xml; charset=hz-gb-2312",
    ] {
        assert_parsed(&data, content_type, "Привет", "koi8-r", false)?;
    }
    Ok(())
}

#[test]
fn test_parse_with_content_type_charset_ignored_for_json_body() -> Result<()> {
    let json = r#"{"version":"https://jsonfeed.org/version/1.1","title":"héllo","items":[]}"#;
    for prefix in [b"".as_slice(), b" \r\n\t", b"\xEF\xBB\xBF"] {
        let data = [prefix, json.as_bytes()].concat();
        assert_parsed(
            &data,
            "application/feed+json; charset=iso-8859-1",
            "héllo",
            "utf-8",
            false,
        )?;
    }
    Ok(())
}

// `Á` ends in 0x81, a Shift_JIS lead byte with no valid trail byte here.
#[test]
fn test_parse_with_content_type_mislabelled_utf8_is_rescued() -> Result<()> {
    let data = rss(None, "aÁ".as_bytes());
    let content_type = "text/xml; charset=shift_jis";
    assert_parsed(&data, content_type, "aÁ", "utf-8", true)?;
    let message = parse_with(&data, content_type)?
        .bozo_exception
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        message.contains("shift_jis") && message.contains("utf-8"),
        "{message}"
    );
    Ok(())
}

#[test]
fn test_parse_with_content_type_undecodable_body_sets_bozo() -> Result<()> {
    assert_parsed(
        &rss(None, b"a\xFFb"),
        "text/xml; charset=utf-8",
        "a\u{FFFD}b",
        "utf-8",
        true,
    )
}

#[test]
fn test_parse_with_content_type_keeps_parser_bozo_exception() -> Result<()> {
    let undecodable = b"<rss version=\"2.0\"><channel><title>a\xFFb</title></item></rss>";
    let decodable = b"<rss version=\"2.0\"><channel><title>ab</title></item></rss>";
    let options = ParseOptions::default();
    let expected = parse_with_content_type(decodable, None, &options)?;
    let actual = parse_with_content_type(undecodable, None, &options)?;
    assert!(expected.bozo_exception.is_some());
    assert!(actual.bozo);
    assert_eq!(actual.bozo_exception, expected.bozo_exception);
    Ok(())
}

#[test]
fn test_decode_document_clean_strips_bom() {
    let decoded = decode_document(b"\xEF\xBB\xBF<a/>", None);
    assert_eq!(decoded.text, "<a/>");
    assert_eq!(decoded.encoding.name(), "utf-8");
    assert_matches!(decoded.outcome, DecodeOutcome::Clean);
}

#[test]
fn test_decode_document_overridden_records_declared_encoding() {
    let decoded = decode_document("aÁ".as_bytes(), Some("text/xml; charset=shift_jis"));
    assert_eq!(decoded.text, "aÁ");
    assert_eq!(decoded.encoding.name(), "utf-8");
    assert_matches!(decoded.outcome,
        DecodeOutcome::Overridden { declared } if declared.name() == "Shift_JIS");
}

#[test]
fn test_decode_document_lossy_keeps_candidate_encoding() {
    let decoded = decode_document(b"\x83e\xFF", Some("text/xml; charset=shift_jis"));
    assert_eq!(decoded.text, "テ\u{FFFD}");
    assert_eq!(decoded.encoding.name(), "shift_jis");
    assert_matches!(decoded.outcome, DecodeOutcome::Lossy);
}
