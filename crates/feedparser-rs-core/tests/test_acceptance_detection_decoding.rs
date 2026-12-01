//! Acceptance tests for format detection and decoding: #551, #552, #556, #558,
//! #563, #564, #577, #580, #581.

use feedparser_rs::compat::is_valid_version;
use feedparser_rs::util::encoding::{convert_to_utf8, detect_encoding};
use feedparser_rs::{
    FeedError, ParseOptions, ParsedFeed, ParserLimits, Result, detect_format, parse,
    parse_str_with_options, parse_with_limits,
};
use std::fmt::Write as _;

const JSON_11: &str = "https://jsonfeed.org/version/1.1";
const DETECTION_CUT: usize = 1024 * 1024;

fn assert_clean_rss(
    data: &[u8],
    version: &str,
    channel_title: &str,
    item_title: &str,
) -> Result<()> {
    assert_eq!(detect_format(data).as_str(), version);
    let feed = parse(data)?;
    assert_eq!(feed.version.as_str(), version);
    assert_eq!(feed.feed.title.as_deref(), Some(channel_title), "{version}");
    assert_eq!(feed.entries.len(), 1, "{version}");
    assert_eq!(feed.entries[0].title.as_deref(), Some(item_title));
    assert!(!feed.bozo, "{version}: {:?}", feed.bozo_exception);
    Ok(())
}

// ── #551: unlisted rss versions ─────────────────────────────────────────────

#[test]
fn test_parse_unlisted_rss_version_is_parsed() -> Result<()> {
    for (attribute, version) in [
        ("2.01", "rss20"),
        ("0.93", "rss093"),
        ("0.94", "rss094"),
        ("3.0", "rss"),
        ("", "rss"),
    ] {
        let xml = format!(
            r#"<rss version="{attribute}"><channel><title>T</title><item><title>a</title></item></channel></rss>"#
        );
        assert_clean_rss(xml.as_bytes(), version, "T", "a")?;
    }
    Ok(())
}

// ── #581: Netscape RSS 0.9 in RDF ───────────────────────────────────────────

#[test]
fn test_parse_rdf_netscape_namespace_is_rss090() -> Result<()> {
    for namespace in [
        "http://my.netscape.com/rdf/simple/0.9/",
        "HTTP://My.Netscape.com/RDF/simple/0.9/",
    ] {
        let xml = format!(
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="{namespace}">
<channel><title>T</title></channel><item><title>a</title></item></rdf:RDF>"#
        );
        assert_clean_rss(xml.as_bytes(), "rss090", "T", "a")?;
    }
    Ok(())
}

// ── #552 / #580: large and escaped JSON feeds ───────────────────────────────

fn assert_json11(data: &[u8], entries: usize) -> Result<()> {
    assert_eq!(detect_format(data).as_str(), "json11");
    let feed = parse(data)?;
    assert_eq!(feed.version.as_str(), "json11");
    assert_eq!(feed.entries.len(), entries);
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn test_detect_format_large_json_with_multibyte_char_at_first_mib() -> Result<()> {
    let build = |padding: &str| {
        format!(
            r#"{{"version":"{JSON_11}","title":"t","items":[{{"id":"1","content_text":"{padding}{}"}}]}}"#,
            "é".repeat(DETECTION_CUT / 2 + 50)
        )
        .into_bytes()
    };
    let feeds = [build(""), build("a")];
    let split_char = |data: &[u8]| data[DETECTION_CUT] & 0xC0 == 0x80;
    assert_ne!(split_char(&feeds[0]), split_char(&feeds[1]));

    for data in &feeds {
        assert_json11(data, 1)?;
    }
    Ok(())
}

/// A feed over 1 MiB whose `version` member follows `items`.
fn version_after_items(version_key: &str, version_value: &str) -> Vec<u8> {
    let filler = "x".repeat(DETECTION_CUT);
    format!(
        r#"{{"items":[{{"id":"1","content_text":"{filler}"}}],"title":"t","{version_key}":"{version_value}"}}"#
    )
    .into_bytes()
}

#[test]
fn test_detect_format_json_version_after_first_mib() -> Result<()> {
    assert_json11(&version_after_items("version", JSON_11), 1)
}

#[test]
fn test_detect_format_json_escaped_version_url_after_first_mib() -> Result<()> {
    let escaped = r"https:\/\/jsonfeed.org\/version\/1.1";
    assert_json11(&version_after_items("version", escaped), 1)
}

#[test]
fn test_detect_format_json_escaped_version_key_after_first_mib() -> Result<()> {
    assert_json11(&version_after_items(r"version", JSON_11), 1)
}

#[test]
fn test_parse_broken_json_after_version_keeps_json_diagnostic() -> Result<()> {
    let truncated = format!(r#"{{"version":"{JSON_11}","items":[{{"#);
    let trailing = format!(r#"{{"version":"{JSON_11}","title":"t","items":[]}} garbage"#);

    for data in [truncated, trailing] {
        assert_eq!(detect_format(data.as_bytes()).as_str(), "json11", "{data}");
        let feed = parse(data.as_bytes())?;
        assert!(feed.bozo, "{data}");
        let message = feed.bozo_exception.unwrap_or_default();
        assert!(message.contains("JSON parse error"), "{data}: {message}");
        assert_eq!(feed.version.as_str(), "", "{data}");
        assert!(feed.entries.is_empty(), "{data}");
    }
    Ok(())
}

// Guard (passes before the change): routing must not accept input without a version.
#[test]
fn test_parse_broken_json_without_version_stays_unrecognized() -> Result<()> {
    let data = br#"{"items":[{"#;
    assert_eq!(detect_format(data).as_str(), "");
    let feed = parse(data)?;
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Feed format not recognized")
    );
    Ok(())
}

// ── #563: declaration label only at the document start ──────────────────────

fn assert_utf8(data: &str, title: &str) -> Result<()> {
    let feed = parse(data.as_bytes())?;
    assert_eq!(feed.encoding, "utf-8", "{data}");
    assert_eq!(feed.feed.title.as_deref(), Some(title), "{data}");
    assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn test_parse_encoding_text_in_json_title_is_not_a_declaration() -> Result<()> {
    assert_utf8(
        &format!(r#"{{"version":"{JSON_11}","title":"encoding='gbk' héllo","items":[]}}"#),
        "encoding='gbk' héllo",
    )
}

#[test]
fn test_parse_encoding_text_in_rss_title_is_not_a_declaration() -> Result<()> {
    assert_utf8(
        r#"<rss version="2.0"><channel><title>encoding='gbk' héllo</title></channel></rss>"#,
        "encoding='gbk' héllo",
    )
}

#[test]
fn test_parse_xml_declaration_inside_json_content_is_ignored() -> Result<()> {
    let data = format!(
        r#"{{"version":"{JSON_11}","title":"t","items":[{{"id":"1","content_html":"<?xml version='1.0' encoding='utf-16'?>"}}]}}"#
    );
    assert_utf8(&data, "t")?;
    assert_eq!(parse(data.as_bytes())?.entries.len(), 1);
    Ok(())
}

#[test]
fn test_detect_encoding_ignores_encoding_text_outside_declaration() {
    let data = b"<rss version=\"2.0\"><channel><title>encoding='gbk'</title></channel></rss>";
    assert_eq!(detect_encoding(data), detect_encoding(b"<rss/>"));
}

// Guard (passes before the change): leading whitespace keeps the declaration honoured.
#[test]
fn test_parse_declaration_after_leading_newline_is_honoured() -> Result<()> {
    let data = b"\n  <?xml version=\"1.0\" encoding=\"koi8-r\"?><rss version=\"2.0\"><channel><title>\xF0\xD2\xC9\xD7\xC5\xD4</title></channel></rss>";
    let feed = parse(data)?;
    assert_eq!(feed.encoding, "koi8-r");
    assert_eq!(feed.feed.title.as_deref(), Some("Привет"));
    Ok(())
}

// Guard (passes before the change): a declaration that lies about utf-16 stays bozo.
#[test]
fn test_parse_lying_utf16_declaration_sets_bozo() -> Result<()> {
    let data = br#"<?xml version="1.0" encoding="utf-16"?><rss version="2.0"><channel><title>T</title></channel></rss>"#;
    let feed = parse(data)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    Ok(())
}

// ── #556: UTF-32 ────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Order {
    Le,
    Be,
}

impl Order {
    const fn name(self) -> &'static str {
        match self {
            Self::Le => "utf-32le",
            Self::Be => "utf-32be",
        }
    }

    const fn unit(self, value: u32) -> [u8; 4] {
        match self {
            Self::Le => value.to_le_bytes(),
            Self::Be => value.to_be_bytes(),
        }
    }

    fn encode(self, text: &str) -> Vec<u8> {
        text.chars().flat_map(|c| self.unit(c.into())).collect()
    }

    fn with_bom(self, text: &str) -> Vec<u8> {
        let mut data = self.unit(0xFEFF).to_vec();
        data.extend(self.encode(text));
        data
    }
}

const UTF32_TITLE: &str = "héllo 😀 𝄞";

fn utf32_rss(order: Order) -> Vec<u8> {
    order.with_bom(&format!(
        r#"<rss version="2.0"><channel><title>{UTF32_TITLE}</title></channel></rss>"#
    ))
}

#[test]
fn test_parse_utf32_bom_documents_are_decoded() -> Result<()> {
    for order in [Order::Le, Order::Be] {
        let feed = parse(&utf32_rss(order))?;
        assert_eq!(feed.encoding, order.name());
        assert_eq!(feed.version.as_str(), "rss20", "{}", order.name());
        assert_eq!(feed.feed.title.as_deref(), Some(UTF32_TITLE));
        assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    }
    Ok(())
}

fn assert_lossy_utf32(order: Order, data: &[u8]) -> Result<ParsedFeed> {
    let feed = parse(data)?;
    assert_eq!(feed.encoding, order.name());
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception,
        Some(format!(
            "document is not valid {}; invalid bytes were replaced",
            order.name()
        ))
    );
    Ok(feed)
}

#[test]
fn test_parse_utf32_truncated_tail_sets_bozo() -> Result<()> {
    for order in [Order::Le, Order::Be] {
        let mut data = utf32_rss(order);
        data.extend([0x41, 0x42]);
        let feed = assert_lossy_utf32(order, &data)?;
        assert_eq!(feed.feed.title.as_deref(), Some(UTF32_TITLE));
    }
    Ok(())
}

#[test]
fn test_parse_utf32_invalid_scalar_is_replaced() -> Result<()> {
    for order in [Order::Le, Order::Be] {
        for scalar in [0x0011_0000, 0xD800] {
            let mut data = order.with_bom(r#"<rss version="2.0"><channel><title>a"#);
            data.extend(order.unit(scalar));
            data.extend(order.encode("b</title></channel></rss>"));
            let feed = assert_lossy_utf32(order, &data)?;
            assert_eq!(
                feed.feed.title.as_deref(),
                Some("a\u{FFFD}b"),
                "{scalar:#x}"
            );
        }
    }
    Ok(())
}

#[test]
fn test_convert_to_utf8_utf32_labels() {
    for order in [Order::Le, Order::Be] {
        let name = order.name();
        assert_eq!(
            convert_to_utf8(&order.with_bom(UTF32_TITLE), name).as_deref(),
            Ok(UTF32_TITLE),
            "{name} with BOM"
        );
        assert_eq!(
            convert_to_utf8(&order.encode(UTF32_TITLE), name).as_deref(),
            Ok(UTF32_TITLE),
            "{name} without BOM"
        );
        assert!(
            convert_to_utf8(&order.unit(0xD800), name).is_err(),
            "{name} invalid unit"
        );
    }
}

// ── #558: is_valid_version ──────────────────────────────────────────────────

#[test]
fn test_is_valid_version_matches_emitted_versions() {
    for version in [
        "rss090", "rss091n", "rss091u", "rss092", "rss093", "rss094", "rss", "rss10", "rss20",
        "atom03", "atom10", "json10", "json11",
    ] {
        assert!(is_valid_version(version), "{version}");
    }
    for version in ["", "rss091"] {
        assert!(!is_valid_version(version), "{version:?}");
    }
}

// ── #564: already decoded input ─────────────────────────────────────────────

fn declared_rss(label: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="{label}"?><rss version="2.0"><channel><title>héllo wörld</title></channel></rss>"#
    )
}

fn assert_str_parsed(text: &str, title: &str) -> Result<()> {
    let feed = parse_str_with_options(text, &ParseOptions::default())?;
    assert_eq!(feed.feed.title.as_deref(), Some(title), "{text}");
    assert_eq!(feed.encoding, "utf-8", "{text}");
    assert!(!feed.bozo, "{text}: {:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn test_parse_str_with_options_ignores_declared_encoding() -> Result<()> {
    for label in [
        "gbk",
        "euc-kr",
        "shift_jis",
        "iso-8859-1",
        "utf-16",
        "utf-32le",
    ] {
        assert_str_parsed(&declared_rss(label), "héllo wörld")?;
    }
    Ok(())
}

#[test]
fn test_parse_str_with_options_strips_leading_bom() -> Result<()> {
    assert_str_parsed(&format!("\u{FEFF}{}", declared_rss("gbk")), "héllo wörld")?;
    assert_str_parsed(
        &format!("\u{FEFF}{{\"version\":\"{JSON_11}\",\"title\":\"t\",\"items\":[]}}"),
        "t",
    )
}

#[test]
fn test_parse_str_with_options_sanitizes_by_default() -> Result<()> {
    let text = r#"<rss version="2.0"><channel><item><description>&lt;p&gt;ok&lt;/p&gt;&lt;script&gt;x()&lt;/script&gt;</description></item></channel></rss>"#;
    let feed = parse_str_with_options(text, &ParseOptions::default())?;
    assert_eq!(
        feed.entries[0].summary,
        parse(text.as_bytes())?.entries[0].summary
    );
    assert_eq!(feed.entries[0].summary.as_deref(), Some("<p>ok</p>"));
    Ok(())
}

#[test]
fn test_parse_str_with_options_rejects_oversized_input() {
    let text = "é".repeat(8);
    let options = ParseOptions {
        limits: ParserLimits {
            max_feed_size_bytes: 10,
            ..ParserLimits::default()
        },
        ..ParseOptions::default()
    };
    assert_too_large(parse_str_with_options(&text, &options));
}

// ── #577: size limit before decoding ────────────────────────────────────────

fn assert_too_large(result: Result<ParsedFeed>) {
    let message = match result {
        Err(FeedError::InvalidFormat(message)) => message,
        other => {
            let outcome = other.map(|feed| feed.bozo_exception);
            assert!(outcome.is_err(), "expected Err, got Ok({outcome:?})");
            format!("{outcome:?}")
        }
    };
    assert!(message.contains("exceeds maximum"), "{message}");
}

#[test]
fn test_parse_with_limits_rejects_oversized_input_of_any_format() {
    let limits = ParserLimits {
        max_feed_size_bytes: 16,
        ..ParserLimits::default()
    };
    let mut garbage = String::new();
    for index in 0..16 {
        let _ = write!(garbage, "garbage {index} ");
    }
    let inputs: [&[u8]; 3] = [
        garbage.as_bytes(),
        br#"{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[]}"#,
        b"\xFF\xFE<\0r\0s\0s\0 \0v\0e\0r\0s\0i\0o\0n\0=\0",
    ];
    for input in inputs {
        assert_too_large(parse_with_limits(input, limits));
    }
}
