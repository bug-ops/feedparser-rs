//! Feed format detection from XML/JSON content

use std::borrow::Cow;
use std::fmt;

use crate::types::FeedVersion;
use quick_xml::{Reader, events::BytesStart, events::Event};
use serde::Deserialize;
use serde::de::{Deserializer as _, IgnoredAny, MapAccess, Visitor};
use serde_json::value::RawValue;

/// Default namespace of an RSS 0.90 `rdf:RDF` document.
const NETSCAPE_RSS090_NS: &str = "http://my.netscape.com/rdf/simple/0.9/";

/// Versions an `<rss>` root can declare.
#[derive(Debug, Clone, Copy)]
pub(super) enum RssDialect {
    V091Netscape,
    V091Userland,
    V092,
    V093,
    V094,
    V20,
    Unknown,
}

impl RssDialect {
    pub(super) const fn version(self) -> FeedVersion {
        match self {
            Self::V091Netscape => FeedVersion::Rss091Netscape,
            Self::V091Userland => FeedVersion::Rss091Userland,
            Self::V092 => FeedVersion::Rss092,
            Self::V093 => FeedVersion::Rss093,
            Self::V094 => FeedVersion::Rss094,
            Self::V20 => FeedVersion::Rss20,
            Self::Unknown => FeedVersion::RssUnknown,
        }
    }
}

/// Versions an `rdf:RDF` root can carry.
#[derive(Debug, Clone, Copy)]
pub(super) enum RdfDialect {
    V090,
    V10,
}

impl RdfDialect {
    pub(super) const fn version(self) -> FeedVersion {
        match self {
            Self::V090 => FeedVersion::Rss090,
            Self::V10 => FeedVersion::Rss10,
        }
    }
}

/// Versions an Atom `<feed>` root can declare.
#[derive(Debug, Clone, Copy)]
pub(super) enum AtomDialect {
    V03,
    V10,
}

impl AtomDialect {
    const fn version(self) -> FeedVersion {
        match self {
            Self::V03 => FeedVersion::Atom03,
            Self::V10 => FeedVersion::Atom10,
        }
    }
}

/// Versions a JSON Feed can be parsed as.
#[derive(Debug, Clone, Copy)]
pub(super) enum JsonFeedDialect {
    V10,
    V11,
    /// Recognized by its members; no known `version` URL.
    Unknown,
}

impl JsonFeedDialect {
    fn from_url(url: &str) -> Option<Self> {
        match url {
            "https://jsonfeed.org/version/1" => Some(Self::V10),
            "https://jsonfeed.org/version/1.1" => Some(Self::V11),
            _ => None,
        }
    }

    const fn version(self) -> FeedVersion {
        match self {
            Self::V10 => FeedVersion::JsonFeed10,
            Self::V11 => FeedVersion::JsonFeed11,
            Self::Unknown => FeedVersion::Unknown,
        }
    }
}

/// Which parser a document is routed to, with the version its root announces.
#[derive(Debug, Clone, Copy)]
pub(super) enum Detected {
    Rss(RssDialect),
    Rdf(RdfDialect),
    Atom(AtomDialect),
    JsonFeed(JsonFeedDialect),
    Unrecognized,
}

impl Detected {
    pub(super) const fn version(self) -> FeedVersion {
        match self {
            Self::Rss(dialect) => dialect.version(),
            Self::Rdf(dialect) => dialect.version(),
            Self::Atom(dialect) => dialect.version(),
            Self::JsonFeed(dialect) => dialect.version(),
            Self::Unrecognized => FeedVersion::Unknown,
        }
    }
}

/// The result of detection, with where to start parsing a damaged document.
#[derive(Debug, Clone, Copy)]
pub(super) struct Detection {
    pub detected: Detected,
    /// Offset of the root element of a document whose prolog is damaged; parse from
    /// there and set bozo. `None` for a document to parse as it is.
    pub resync_at: Option<usize>,
}

impl Detection {
    const fn intact(detected: Detected) -> Self {
        Self {
            detected,
            resync_at: None,
        }
    }
}

/// Auto-detect feed format from raw data
///
/// Examines the input data to determine the feed format by analyzing:
/// 1. Whether it's JSON (starts with `{`) → JSON Feed, from the top-level `version`,
///    or from the members `feed_url`, or `items` with `title` or `home_page_url`
/// 2. Root XML element name and attributes → RSS or Atom
///
/// A damaged XML declaration, or markup before the root element, does not hide it.
///
/// Detection only routes; it does not validate. Truncated or malformed input that
/// announces a known version is reported as that version, and parsing it sets `bozo`.
/// A JSON Feed recognized only by its members is reported as `Unknown`.
///
/// # Arguments
///
/// * `data` - Raw feed data (XML or JSON)
///
/// # Returns
///
/// * `FeedVersion` - Detected format, or `Unknown` if unrecognized
///
/// # Examples
///
/// ```
/// use feedparser_rs::{detect_format, FeedVersion};
///
/// let rss = br#"<?xml version="1.0"?><rss version="2.0"></rss>"#;
/// assert_eq!(detect_format(rss), FeedVersion::Rss20);
///
/// let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom"></feed>"#;
/// assert_eq!(detect_format(atom), FeedVersion::Atom10);
/// ```
#[must_use]
pub fn detect_format(data: &[u8]) -> FeedVersion {
    detect_document(data).detected.version()
}

/// [`detect_format`] keeping the root kind, so the caller can pick a parser, and
/// locating the root element behind a damaged prolog.
pub(super) fn detect_document(data: &[u8]) -> Detection {
    if data.trim_ascii_start().starts_with(b"{") {
        Detection::intact(detect_json_feed(data))
    } else {
        detect_xml(data)
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum TopLevelKey {
    Version,
    #[serde(rename = "feed_url")]
    FeedUrl,
    /// Either member tells a generic `items` list apart from a feed.
    #[serde(rename = "title", alias = "home_page_url")]
    TitleOrHomePage,
    Items,
    #[serde(other)]
    Other,
}

/// The top-level members that decide whether a JSON document is a feed.
#[derive(Default)]
struct JsonShape {
    dialect: Option<JsonFeedDialect>,
    feed_url: bool,
    title_or_home_page: bool,
    items: bool,
}

impl JsonShape {
    /// The narrow rule for a document without a known `version`: a generic `items`
    /// member alone is common in unrelated JSON.
    const fn detected(&self) -> Detected {
        match self.dialect {
            Some(dialect) => Detected::JsonFeed(dialect),
            None if self.feed_url || (self.items && self.title_or_home_page) => {
                Detected::JsonFeed(JsonFeedDialect::Unknown)
            }
            None => Detected::Unrecognized,
        }
    }
}

/// Records each top-level key as it is read, so a later syntax error keeps it.
struct ShapeProbe<'a>(&'a mut JsonShape);

impl<'de> Visitor<'de> for ShapeProbe<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<TopLevelKey>()? {
            match key {
                TopLevelKey::Version => {
                    // Read raw: a non-string `version` must not end the probe.
                    let raw = map.next_value::<&RawValue>()?;
                    self.0.dialect = serde_json::from_str::<String>(raw.get())
                        .ok()
                        .as_deref()
                        .and_then(JsonFeedDialect::from_url);
                    continue;
                }
                TopLevelKey::FeedUrl => self.0.feed_url = true,
                TopLevelKey::TitleOrHomePage => self.0.title_or_home_page = true,
                TopLevelKey::Items => self.0.items = true,
                TopLevelKey::Other => {}
            }
            map.next_value::<IgnoredAny>()?;
        }
        Ok(())
    }
}

/// Streams over the whole document without building a DOM.
fn detect_json_feed(data: &[u8]) -> Detected {
    let mut shape = JsonShape::default();
    // The probe's result is dropped on purpose: `shape` holds all that routing needs.
    drop(serde_json::Deserializer::from_slice(data).deserialize_map(ShapeProbe(&mut shape)));
    shape.detected()
}

/// Returns true if the data contains the Netscape RSS 0.91 DOCTYPE declaration.
///
/// Python feedparser uses this to distinguish `rss091n` (Netscape) from `rss091u` (Userland).
fn has_netscape_rss091_doctype(data: &[u8]) -> bool {
    // Only scan the first 512 bytes — DOCTYPE always appears before the root element
    let probe = &data[..data.len().min(512)];
    // The canonical Netscape DOCTYPE system identifier
    probe
        .array_windows()
        .any(|w| w == b"Netscape Communications")
}

/// Routes an XML document by its root element.
///
/// When the document does not start with a feed root that can be read, the first feed
/// root found anywhere in it is used.
fn detect_xml(data: &[u8]) -> Detection {
    match read_root(data) {
        Some(detected @ (Detected::Rss(_) | Detected::Rdf(_) | Detected::Atom(_))) => {
            Detection::intact(detected)
        }
        _ => find_feed_root(data)
            .and_then(|at| {
                let detected = read_root(&data[at..])?;
                (!matches!(detected, Detected::Unrecognized)).then_some(Detection {
                    detected: with_document_doctype(detected, data),
                    resync_at: Some(at),
                })
            })
            .unwrap_or(Detection::intact(Detected::Unrecognized)),
    }
}

/// The verdict on the first element of `data`, `None` if none can be read.
fn read_root(data: &[u8]) -> Option<Detected> {
    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                return Some(match e.local_name().as_ref() {
                    "rss" => Detected::Rss(rss_dialect(&e, data)),
                    "rdf:RDF" | "RDF" => Detected::Rdf(rdf_dialect(&e)),
                    "feed" => Detected::Atom(atom_dialect(&e)),
                    _ => Detected::Unrecognized,
                });
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }
}

/// The Netscape doctype precedes the root, so it is looked for in the whole document.
fn with_document_doctype(detected: Detected, data: &[u8]) -> Detected {
    match detected {
        Detected::Rss(RssDialect::V091Userland) if has_netscape_rss091_doctype(data) => {
            Detected::Rss(RssDialect::V091Netscape)
        }
        other => other,
    }
}

/// HTML elements that never have content, so their start tags open no level.
const VOID_ELEMENTS: [&[u8]; 14] = [
    b"area", b"base", b"br", b"col", b"embed", b"hr", b"img", b"input", b"link", b"meta", b"param",
    b"source", b"track", b"wbr",
];

/// Offset of the first `<rss`, `<feed`, `<RDF` or `<prefix:RDF` start tag that is not
/// inside another element, a comment or a CDATA section.
///
/// Markup before a feed (such as a server warning) closes what it opens, whereas a page
/// that merely quotes a feed nests it, so only a candidate at depth 0 is a root.
fn find_feed_root(data: &[u8]) -> Option<usize> {
    let mut at = 0;
    let mut depth: usize = 0;
    loop {
        at += data.get(at..)?.iter().position(|&b| b == b'<')?;
        let tag = &data[at + 1..];
        let section = [(&b"!--"[..], &b"-->"[..]), (&b"![CDATA["[..], &b"]]>"[..])]
            .into_iter()
            .find_map(|(open, close)| Some((open.len(), tag.strip_prefix(open)?, close)));
        if let Some((open, body, close)) = section {
            // An unterminated section holds the rest of the input; searching it again
            // from each `<` inside would be quadratic.
            let end = find(body, close)?;
            at += 1 + open + end + close.len();
            continue;
        }
        if tag.starts_with(b"/") {
            depth = depth.saturating_sub(1);
        } else if tag.first().is_some_and(u8::is_ascii_alphabetic) {
            let name_end = tag
                .iter()
                .position(|&b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/' | b'<'))?;
            let name = &tag[..name_end];
            let is_root = matches!(name, b"rss" | b"feed")
                || name.rsplit(|&b| b == b':').next() == Some(b"RDF");
            if depth == 0 && is_root && tag[name_end] != b'<' {
                return Some(at);
            }
            let tag_end = tag.iter().position(|&b| matches!(b, b'>' | b'<'))?;
            let closed = tag[tag_end] == b'>' && tag[..tag_end].ends_with(b"/");
            if !closed && !VOID_ELEMENTS.iter().any(|v| name.eq_ignore_ascii_case(v)) {
                depth += 1;
                // Script and style content is not markup.
                if name.eq_ignore_ascii_case(b"script") || name.eq_ignore_ascii_case(b"style") {
                    at += 1 + find_end_tag(tag, name)?;
                    continue;
                }
            }
        }
        at += 1;
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Offset of `</name`, ignoring the case of `name`.
fn find_end_tag(haystack: &[u8], name: &[u8]) -> Option<usize> {
    haystack.windows(name.len() + 2).position(|w| {
        w.strip_prefix(b"</")
            .is_some_and(|found| found.eq_ignore_ascii_case(name))
    })
}

fn attribute<'a>(element: &'a BytesStart<'_>, key: &str) -> Option<Cow<'a, str>> {
    element
        .attributes()
        .flatten()
        .find(|attr| attr.key.as_ref() == key)
        .map(|attr| attr.value)
}

fn rss_dialect(root: &BytesStart<'_>, data: &[u8]) -> RssDialect {
    let Some(version) = attribute(root, "version") else {
        return RssDialect::Unknown;
    };
    match version.as_ref() {
        "0.91" if has_netscape_rss091_doctype(data) => RssDialect::V091Netscape,
        "0.91" => RssDialect::V091Userland,
        "0.92" => RssDialect::V092,
        "0.93" => RssDialect::V093,
        "0.94" => RssDialect::V094,
        other if other.starts_with("2.") => RssDialect::V20,
        _ => RssDialect::Unknown,
    }
}

fn rdf_dialect(root: &BytesStart<'_>) -> RdfDialect {
    if attribute(root, "xmlns").is_some_and(|ns| ns.eq_ignore_ascii_case(NETSCAPE_RSS090_NS)) {
        RdfDialect::V090
    } else {
        RdfDialect::V10
    }
}

fn atom_dialect(root: &BytesStart<'_>) -> AtomDialect {
    let is_atom03 = root.attributes().flatten().any(|attr| {
        attr.key.as_ref() == "xmlns" && attr.value.as_ref() == "http://purl.org/atom/ns#"
    });
    if is_atom03 {
        AtomDialect::V03
    } else {
        AtomDialect::V10
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_rss20() {
        let xml = br#"<?xml version="1.0"?><rss version="2.0"></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss20);
    }

    #[test]
    fn test_detect_rss_no_version() {
        let xml = br#"<?xml version="1.0"?><rss></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::RssUnknown);
    }

    #[test]
    fn test_detect_rss091_userland() {
        let xml = br#"<rss version="0.91"></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss091Userland);
    }

    #[test]
    fn test_detect_rss091_netscape() {
        let xml = br#"<?xml version="1.0"?>
<!DOCTYPE rss PUBLIC "-//Netscape Communications//DTD RSS 0.91//EN"
    "http://my.netscape.com/publish/formats/rss-0.91.dtd">
<rss version="0.91"></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss091Netscape);
    }

    #[test]
    fn test_detect_rss092() {
        let xml = br#"<rss version="0.92"></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss092);
    }

    #[test]
    fn test_detect_rss_version_090() {
        let xml = br#"<rss version="0.90"></rss>"#;
        assert_eq!(detect_format(xml), FeedVersion::RssUnknown);
    }

    #[test]
    fn test_detect_rss10_rdf() {
        let xml = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"></rdf:RDF>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss10);
    }

    #[test]
    fn test_detect_rss10_rdf_uppercase() {
        let xml = br#"<RDF xmlns="http://www.w3.org/1999/02/22-rdf-syntax-ns#"></RDF>"#;
        assert_eq!(detect_format(xml), FeedVersion::Rss10);
    }

    #[test]
    fn test_detect_atom10() {
        let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"></feed>"#;
        assert_eq!(detect_format(xml), FeedVersion::Atom10);
    }

    #[test]
    fn test_detect_atom10_no_xmlns() {
        let xml = br"<feed></feed>";
        assert_eq!(detect_format(xml), FeedVersion::Atom10);
    }

    #[test]
    fn test_detect_atom03() {
        let xml = br#"<feed xmlns="http://purl.org/atom/ns#"></feed>"#;
        assert_eq!(detect_format(xml), FeedVersion::Atom03);
    }

    #[test]
    fn test_detect_json_feed_10() {
        let json = br#"{"version": "https://jsonfeed.org/version/1", "title": "Test"}"#;
        assert_eq!(detect_format(json), FeedVersion::JsonFeed10);
    }

    #[test]
    fn test_detect_json_feed_11() {
        let json = br#"{"version": "https://jsonfeed.org/version/1.1"}"#;
        assert_eq!(detect_format(json), FeedVersion::JsonFeed11);
    }

    #[test]
    fn test_detect_unknown_xml() {
        let xml = br"<unknown></unknown>";
        assert_eq!(detect_format(xml), FeedVersion::Unknown);
    }

    #[test]
    fn test_detect_invalid_xml() {
        let xml = b"not xml at all";
        assert_eq!(detect_format(xml), FeedVersion::Unknown);
    }

    #[test]
    fn test_detect_whitespace_before_json() {
        let json = b"  \n  {\"version\": \"https://jsonfeed.org/version/1.1\"}";
        assert_eq!(detect_format(json), FeedVersion::JsonFeed11);
    }

    #[test]
    fn test_detect_whitespace_before_xml() {
        let xml = b"  \n  <?xml version=\"1.0\"?><rss version=\"2.0\"></rss>";
        assert_eq!(detect_format(xml), FeedVersion::Rss20);
    }

    #[test]
    fn test_damaged_prolog_locates_the_root() {
        let xml = b"<br />\n<!-- <feed> -->\n<rss version=\"2.0\"></rss>";
        let detection = detect_document(xml);
        assert_eq!(detection.detected.version(), FeedVersion::Rss20);
        assert_eq!(detection.resync_at, Some(23));
    }

    #[test]
    fn test_feed_quoted_in_a_page_is_not_a_root() {
        for page in [
            r#"<html><body><pre><rss version="2.0"></pre></body></html>"#,
            r#"<html><head><script>var s = "</p><feed>";</script></head></html>"#,
            r"<!DOCTYPE html><html><br><div><rdf:RDF></div></html>",
        ] {
            assert_eq!(
                detect_format(page.as_bytes()),
                FeedVersion::Unknown,
                "{page}"
            );
        }
    }

    #[test]
    fn test_warnings_before_a_feed_are_skipped() {
        let xml = b"<br>\n<b>Warning</b>: x<br />\n<rss version=\"2.0\"></rss>";
        assert_eq!(detect_format(xml), FeedVersion::Rss20);
    }

    #[test]
    fn test_intact_document_needs_no_resync() {
        let detection = detect_document(b"<?xml version=\"1.0\"?><rss></rss>");
        assert!(detection.resync_at.is_none());
    }

    #[test]
    fn test_detect_empty_data() {
        let data = b"";
        assert_eq!(detect_format(data), FeedVersion::Unknown);
    }

    #[test]
    fn test_detect_json_last_top_level_version_wins() {
        let url = "https://jsonfeed.org/version/1.1";
        for (json, expected) in [
            (
                format!(r#"{{"version":"x","version":"{url}"}}"#),
                FeedVersion::JsonFeed11,
            ),
            (
                format!(r#"{{"version":"{url}","version":null}}"#),
                FeedVersion::Unknown,
            ),
            (
                format!(r#"{{"nested":{{"version":"{url}"}}}}"#),
                FeedVersion::Unknown,
            ),
            (r#"{"version":1}"#.to_string(), FeedVersion::Unknown),
        ] {
            assert_eq!(detect_format(json.as_bytes()), expected, "{json}");
        }
    }

    #[test]
    fn test_detect_json_deep_nesting_does_not_overflow() {
        let json = format!(
            r#"{{"a":{}{},"version":"https://jsonfeed.org/version/1.1"}}"#,
            "[".repeat(100_000),
            "]".repeat(100_000)
        );
        assert_eq!(detect_format(json.as_bytes()), FeedVersion::JsonFeed11);
    }

    #[test]
    fn test_json_the_parser_rejects_after_version_is_routed_and_bozo() -> crate::Result<()> {
        let nested = format!("{}{}", "[".repeat(200), "]".repeat(200));
        for value in [nested.as_str(), "1e999", r#""\q""#] {
            let json = format!(r#"{{"version":"https://jsonfeed.org/version/1.1","_x":{value}}}"#);
            assert_eq!(
                detect_format(json.as_bytes()),
                FeedVersion::JsonFeed11,
                "{value}"
            );

            let feed = crate::parse(json.as_bytes())?;
            assert!(feed.bozo, "{value}");
            let message = feed.bozo_exception.unwrap_or_default();
            assert!(message.contains("JSON parse error"), "{value}: {message}");
        }
        Ok(())
    }
}
