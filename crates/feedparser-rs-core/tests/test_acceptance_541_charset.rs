//! Acceptance tests for #541: one charset parser, and decoding that agrees with
//! `feed.encoding` and `bozo`, observed through the public API.

#![allow(missing_docs)]

use feedparser_rs::util::encoding::extract_charset_from_content_type;
use feedparser_rs::{Result, parse};

#[test]
fn test_extract_charset_from_content_type_parameter_forms() {
    let cases: &[(&str, Option<&str>)] = &[
        ("text/xml; Charset=ISO-8859-1", Some("windows-1252")),
        ("text/xml; charset='utf-8'", Some("UTF-8")),
        ("text/xml; charset = utf-8 ", Some("UTF-8")),
        ("text/xml; xcharset=koi8-r; charset=utf-8", Some("UTF-8")),
        ("text/xml; foo=charset=koi8-r", None),
        ("charset=koi8-r", None),
        ("text/xml; charset=koi8-r; charset=utf-8", Some("KOI8-R")),
        ("text/xml; charset=\"utf-8", None),
        ("text/xml; charset=", None),
        ("text/xml; charset=\"\"", None),
        ("text/xml; charset=no-such-label", None),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            extract_charset_from_content_type(input),
            expected,
            "{input}"
        );
    }
}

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

fn assert_decoded(data: &[u8], title: &str, encoding: &str, bozo: bool) -> Result<()> {
    let feed = parse(data)?;
    assert_eq!(feed.feed.title.as_deref(), Some(title));
    assert_eq!(feed.encoding, encoding);
    assert_eq!(feed.bozo, bozo, "bozo: {:?}", feed.bozo_exception);
    Ok(())
}

fn bozo_message(data: &[u8]) -> Result<String> {
    Ok(parse(data)?
        .bozo_exception
        .unwrap_or_default()
        .to_ascii_lowercase())
}

#[test]
fn test_parse_undecodable_utf8_sets_bozo() -> Result<()> {
    let data = rss(None, b"a\xFFb");
    assert_decoded(&data, "a\u{FFFD}b", "utf-8", true)?;
    let message = bozo_message(&data)?;
    assert!(message.contains("utf-8"), "{message}");
    Ok(())
}

// `Á` ends in 0x81, a Shift_JIS lead byte with no valid trail byte here.
#[test]
fn test_parse_mislabelled_utf8_is_rescued_with_bozo() -> Result<()> {
    let data = rss(Some("shift_jis"), "aÁ".as_bytes());
    assert_decoded(&data, "aÁ", "utf-8", true)?;
    let message = bozo_message(&data)?;
    assert!(
        message.contains("shift_jis") && message.contains("utf-8"),
        "{message}"
    );
    Ok(())
}

#[test]
fn test_parse_lossy_multibyte_keeps_declared_encoding_text() -> Result<()> {
    // Shift_JIS "テスト" followed by a byte that is invalid in both Shift_JIS and UTF-8.
    let data = rss(Some("shift_jis"), b"\x83e\x83X\x83g\xFF");
    assert_decoded(&data, "テスト\u{FFFD}", "shift_jis", true)
}

#[test]
fn test_parse_replacement_label_is_skipped() -> Result<()> {
    let data = rss(Some("iso-2022-kr"), "héllo".as_bytes());
    assert_decoded(&data, "héllo", "utf-8", false)
}

#[test]
fn test_parse_unknown_label_falls_back_to_utf8() -> Result<()> {
    let data = rss(Some("no-such-label"), "héllo".as_bytes());
    assert_decoded(&data, "héllo", "utf-8", false)
}

#[test]
fn test_parse_utf32_bom_reports_encoding_actually_used() -> Result<()> {
    let le = parse(b"\xFF\xFE\x00\x00<\x00\x00\x00")?;
    assert_eq!(le.encoding, "utf-16le");

    let be = parse(b"\x00\x00\xFE\xFF\x00\x00\x00<")?;
    assert_eq!(be.encoding, "utf-8");
    assert!(be.bozo);
    Ok(())
}
