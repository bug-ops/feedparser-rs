//! Common parsing utilities shared between RSS and Atom parsers
//!
//! This module eliminates code duplication by providing shared functionality
//! for XML parsing operations used by both feed formats.

use super::context::{EntryCtx, XmlCtx, XmlReader};
use crate::{
    ParserLimits,
    error::{FeedError, Result},
    namespace::georss::{self, GeoLocation, GeoType},
    types::{
        Entry, FeedField, FeedMeta, FeedVersion, Image, ItunesEntryMeta, ItunesFeedMeta,
        MediaContent, MediaThumbnail, ParsedFeed, Person, PodcastMeta, Tag, TextConstruct,
        TextType, TypeOrigin, Url,
    },
    util::{
        base_url::BaseUrlContext,
        sanitize::{MarkupSignal, markup_signal},
        text::truncate_to_length,
    },
};
use quick_xml::events::{BytesRef, BytesStart, BytesText, Event, attributes::Attribute};
use std::{borrow::Cow, ops::Range};

pub use crate::types::{FromAttributes, LimitedCollectionExt};

/// Initial capacity for XML event buffer (fits most elements)
pub const EVENT_BUFFER_CAPACITY: usize = 1024;

/// Initial capacity for text content (typical field size)
pub const TEXT_BUFFER_CAPACITY: usize = 256;

/// Longest `xml:lang` or JSON Feed `language` value that is read; longer ones are
/// treated as absent. RFC 5646 asks implementations to support 35 characters.
pub const MAX_LANGUAGE_TAG_LEN: usize = 64;

/// Largest feed-level author data that entries without authors inherit.
pub const MAX_INHERITED_AUTHOR_BYTES: usize = 2048;

/// Bytes that copying the feed-level authors into one entry would duplicate.
pub fn inheritable_author_bytes(authors: &[Person], author: Option<&str>) -> usize {
    let people: usize = authors
        .iter()
        .flat_map(|person| {
            [
                person.name.as_deref(),
                person.email.as_deref(),
                person.uri.as_deref(),
                person.avatar.as_deref(),
            ]
        })
        .flatten()
        .map(str::len)
        .sum();
    people + author.map_or(0, str::len)
}

/// Initialize a `ParsedFeed` with common setup for any format
#[inline]
pub fn init_feed(version: FeedVersion) -> ParsedFeed {
    let mut feed = ParsedFeed::new();
    feed.version = version;
    feed
}

/// Input bytes per reserved entry. An `Entry` is about 2 KiB, so this keeps the reservation
/// near twice the input size, which the heap-proportionality tests allow; a smaller value
/// would let a large input without entries reserve far more than it parses into.
const ENTRY_BYTES_ESTIMATE: usize = 1024;

/// Entries to reserve for an input of `data_len` bytes: proportional to the input, so a
/// small feed reserves next to nothing, and never more than `limits.max_entries`.
///
/// Growing the entry vector from empty by doubling holds the old and the new buffer at
/// once and peaks well above the final size (#591). A low estimate only means the vector
/// still grows, from a larger start.
#[inline]
pub fn entry_capacity_hint(data_len: usize, limits: &ParserLimits) -> usize {
    limits.max_entries.min(data_len / ENTRY_BYTES_ESTIMATE)
}

/// Build a `summary_detail`-style `TextConstruct` from a content block.
///
/// Used when `entry.summary` is back-filled from `entry.content[0]` (RSS
/// `content:encoded`, Atom `<content>`) so the derived summary carries the
/// content block's declared type instead of losing it. Unlabeled or
/// unrecognized content types map to `Html` (fail-closed) via
/// `TextType::from_type_attr`; `origin` says whether the format declares it.
#[inline]
pub fn text_construct_from_content(
    content: &crate::types::Content,
    origin: TypeOrigin,
) -> TextConstruct {
    TextConstruct {
        value: content.value.clone(),
        content_type: content
            .content_type
            .as_deref()
            .map_or(TextType::Html, TextType::from_type_attr),
        language: content.language.clone(),
        base: content.base.clone(),
        origin,
    }
}

/// Check nesting depth and return error if exceeded
///
/// This is a standalone helper for parsers that don't use `ParseContext`.
#[inline]
pub fn check_depth(depth: usize, max_depth: usize) -> Result<()> {
    if depth > max_depth {
        return Err(FeedError::InvalidFormat(format!(
            "XML nesting depth {depth} exceeds maximum {max_depth}"
        )));
    }
    Ok(())
}

/// Extract local name from namespaced element if prefix matches
///
/// Validates tag name contains only alphanumeric characters and hyphens
/// to prevent injection attacks.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(extract_ns_local_name(b"dc:creator", b"dc:"), Some("creator"));
/// assert_eq!(extract_ns_local_name(b"dc:creator", b"atom:"), None);
/// assert_eq!(extract_ns_local_name(b"dc:<script>", b"dc:"), None); // Invalid chars
/// ```
#[inline]
pub fn extract_ns_local_name<'a>(name: &'a [u8], prefix: &[u8]) -> Option<&'a str> {
    if name.starts_with(prefix) {
        let tag_name = std::str::from_utf8(&name[prefix.len()..]).ok()?;
        // Security: validate tag name (alphanumeric, hyphen, underscore only)
        if !tag_name.is_empty()
            && tag_name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            Some(tag_name)
        } else {
            None
        }
    } else {
        None
    }
}

/// Check if element is a GML (Geography Markup Language) namespaced tag
///
/// Used to recognize `gml:Point`, `gml:LineString`, `gml:pos`, etc. nested
/// inside `georss:where` for the `GeoRSS` GML profile.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(is_gml_tag(b"gml:Point"), Some("Point"));
/// assert_eq!(is_gml_tag(b"georss:point"), None);
/// ```
#[inline]
pub fn is_gml_tag(name: &[u8]) -> Option<&str> {
    extract_ns_local_name(name, b"gml:")
}

/// Whether a W3C Basic Geo element carries a coordinate to read.
///
/// Others, such as `geo:Point`, wrap coordinates and must stay unconsumed so
/// that their children reach the enclosing loop.
pub fn is_geo_coordinate(local: &str) -> bool {
    matches!(local, "lat" | "long" | "lon")
}

/// Error message for malformed XML attributes
pub const MALFORMED_ATTRIBUTES_ERROR: &str = "Malformed XML attributes";

/// Extract attributes as owned key-value pairs
/// Returns (attributes, `has_errors`) tuple where `has_errors` indicates
/// if any attribute parsing errors occurred (for bozo flag)
///
/// Note: Keys are cloned to `Vec<u8>` because `quick_xml::Attribute` owns the key
/// data only for the lifetime of the event, but we need to store attributes across
/// multiple parsing calls in `parse_enclosure` and other functions.
///
/// Pre-allocates space for 4 attributes (typical for enclosures: url, type, length, maybe one more)
#[inline]
pub fn collect_attributes(e: &BytesStart<'_>) -> (Vec<(Vec<u8>, String)>, bool) {
    let mut has_errors = false;
    let mut attrs = Vec::with_capacity(4);

    for result in e.attributes() {
        match result {
            Ok(attr) => attrs.push((
                attr.key.as_ref().as_bytes().to_vec(),
                attribute_value(&attr).into_owned(),
            )),
            Err(_) => {
                has_errors = true;
            }
        }
    }

    (attrs, has_errors)
}

/// Extract xml:base attribute from element
///
/// Returns the base URL string if xml:base attribute exists.
/// Respects `max_attribute_length` limit for `DoS` protection.
///
/// # Arguments
///
/// * `element` - The XML element to extract xml:base from
/// * `max_attr_length` - Maximum allowed attribute length (`DoS` protection)
///
/// # Returns
///
/// * `Some(String)` - The xml:base value if found and within length limit
/// * `None` - If attribute not found or exceeds length limit
///
/// # Examples
///
/// ```ignore
/// use feedparser_rs::parser::common::extract_xml_base;
///
/// let element = /* BytesStart from quick-xml */;
/// if let Some(base) = extract_xml_base(&element, 1024) {
///     println!("Base URL: {}", base);
/// }
/// ```
pub fn extract_xml_base(
    element: &quick_xml::events::BytesStart,
    max_attr_length: usize,
) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attr| {
            let key = attr.key.as_ref();
            key == "xml:base" || key == "base"
        })
        .filter(|attr| attr.value.len() <= max_attr_length)
        .map(|attr| attribute_value(&attr).into_owned())
}

/// The context under `element`'s `xml:base`.
pub(super) fn scoped_base<'a>(
    base: &'a BaseUrlContext,
    element: &BytesStart<'_>,
    max_attribute_length: usize,
) -> Cow<'a, BaseUrlContext> {
    extract_xml_base(element, max_attribute_length)
        .map(|xml_base| base.child_with_base(&xml_base))
        .map_or(Cow::Borrowed(base), Cow::Owned)
}

/// Runs `read` with the base in effect inside `element`, a child of an item or entry.
///
/// This is where the child's own `xml:base` applies: its handlers only use `ctx.base`.
pub(super) fn in_element_scope<T>(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    read: impl FnOnce(&mut EntryCtx) -> T,
) -> T {
    let base = scoped_base(ctx.base, element, ctx.xml.limits.max_attribute_length);
    let mut child = EntryCtx {
        xml: ctx.xml.reborrow(),
        base: &base,
        lang: ctx.lang,
        bozo_reason: ctx.bozo_reason,
    };
    let result = read(&mut child);
    ctx.bozo_reason = child.bozo_reason;
    result
}

/// Extract xml:lang attribute from element
///
/// Returns the language code if xml:lang or lang attribute exists.
/// Respects `max_attribute_length` limit for `DoS` protection.
///
/// # Arguments
///
/// * `element` - The XML element to extract xml:lang from
/// * `max_attr_length` - Maximum allowed attribute length (`DoS` protection)
///
/// # Returns
///
/// * `Some(String)` - The xml:lang value if found and within length limit
/// * `None` - If attribute not found, or longer than `max_attr_length` or
///   [`MAX_LANGUAGE_TAG_LEN`]
///
/// # Examples
///
/// ```ignore
/// use feedparser_rs::parser::common::extract_xml_lang;
///
/// let element = /* BytesStart from quick-xml */;
/// if let Some(lang) = extract_xml_lang(&element, 1024) {
///     println!("Language: {}", lang);
/// }
/// ```
pub fn extract_xml_lang(
    element: &quick_xml::events::BytesStart,
    max_attr_length: usize,
) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attr| {
            let key = attr.key.as_ref();
            key == "xml:lang" || key == "lang"
        })
        .filter(|attr| attr.value.len() <= max_attr_length.min(MAX_LANGUAGE_TAG_LEN))
        .map(|attr| attribute_value(&attr).into_owned())
}

/// Extract XML namespace declarations from element attributes.
///
/// Collects all `xmlns` and `xmlns:prefix` attributes from the element and inserts
/// them into `feed.namespaces`. Follows Python feedparser key format:
/// - `xmlns="URI"` → key `""` (empty string for default namespace)
/// - `xmlns:dc="URI"` → key `"dc"` (prefix without colon)
///
/// Sets `feed.bozo = true` when:
/// - The number of namespaces exceeds `limits.max_namespaces`
/// - A namespace URI exceeds `limits.max_attribute_length`
/// - A namespace attribute value cannot be unescaped or decoded
///
/// # Arguments
///
/// * `element` - The XML element containing xmlns attributes
/// * `feed` - The feed to populate namespaces into
/// * `limits` - Parser limits for `DoS` protection
pub fn extract_namespaces(
    element: &quick_xml::events::BytesStart,
    feed: &mut ParsedFeed,
    limits: &ParserLimits,
) {
    for result in element.attributes() {
        let Ok(attr) = result else { continue };

        let key = attr.key.as_ref();

        // Determine namespace prefix: "" for xmlns, "prefix" for xmlns:prefix
        let prefix = if key == "xmlns" {
            String::new()
        } else if let Some(suffix) = key.strip_prefix("xmlns:") {
            suffix.to_string()
        } else {
            continue;
        };

        if attr.value.len() > limits.max_attribute_length {
            feed.bozo = true;
            feed.bozo_exception = Some(format!(
                "Namespace URI exceeds maximum attribute length of {} bytes",
                limits.max_attribute_length
            ));
            continue;
        }

        let uri = attribute_value(&attr).into_owned();

        if feed.namespaces.len() >= limits.max_namespaces {
            feed.bozo = true;
            feed.bozo_exception = Some(format!(
                "Namespace limit exceeded: {}",
                limits.max_namespaces
            ));
            break;
        }

        feed.namespaces.insert(prefix, uri);
    }
}

/// What a text read does with the text around child elements.
#[derive(Clone, Copy)]
enum ChildText {
    /// Prose: all of it is the value.
    Keep,
    /// Dates, URLs, ids, names: the value ends at the first child's end tag.
    Ignore,
}

/// Read the value of a non-prose element (handles text and CDATA).
///
/// Collection stops at the first end tag of a child element, so structured
/// children are not glued together (`<author><name>A</name><uri>u</uri></author>`
/// is `A`). The element is still consumed up to its own end tag.
///
/// An unresolvable entity reference is kept as written; the reader records it and
/// marks the feed as bozo. Unlike feedparser-py (which treats all entities
/// atomically and fails if any one fails), each entity is resolved independently.
/// This is a known deviation.
pub fn read_text(reader: &mut XmlReader<'_>, buf: &mut Vec<u8>, limits: &ParserLimits) -> String {
    read_element_text(reader, buf, limits, ChildText::Ignore)
}

/// The value of a prose element that is sanitized after parsing.
///
/// A value that holds markup must never be stored as plain text, so that the
/// sanitizer cannot skip it.
pub enum Prose {
    /// Decoded text of an element without child elements.
    Text(String),
    /// Serialized inner markup of an element with child elements.
    Markup(String),
}

impl Prose {
    /// The value, whatever it holds.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Text(value) | Self::Markup(value) => value,
        }
    }

    /// The value, for a field that is sanitized whatever it holds.
    pub fn into_string(self) -> String {
        match self {
            Self::Text(value) | Self::Markup(value) => value,
        }
    }

    /// The value with a type guessed for a field that declares none: text without
    /// markup is plain text, markup in a string is HTML, child elements are XHTML.
    pub fn typed_guessed(self) -> (String, TextType) {
        let declared = if markup_signal(self.as_str()) == MarkupSignal::Plain {
            TextType::Text
        } else {
            TextType::Html
        };
        self.typed(declared)
    }

    /// The value with its type: markup is xhtml, whatever type the feed declared.
    pub fn typed(self, declared: TextType) -> (String, TextType) {
        match self {
            Self::Text(value) => (value, declared),
            Self::Markup(value) => (value, TextType::Xhtml),
        }
    }
}

/// What a CDATA section stands for once a prose value holds markup.
#[derive(Clone, Copy)]
pub enum CData {
    /// Markup, as in the HTML that feeds wrap in CDATA.
    Markup,
    /// Literal text, for an element declared to be plain text.
    Literal,
}

/// Read a prose element whose value is sanitized after parsing, keeping child markup.
///
/// Markup follows the rules of [`read_xhtml_content`], including its limits, except
/// that CDATA sections stay markup.
pub fn read_prose(reader: &mut XmlReader<'_>, buf: &mut Vec<u8>, limits: &ParserLimits) -> Prose {
    read_prose_with(reader, buf, limits, CData::Markup)
}

/// [`read_prose`] with an explicit meaning of CDATA sections.
pub fn read_prose_with(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    cdata: CData,
) -> Prose {
    read_prose_in(reader, buf, limits, cdata, XhtmlWrapper::Disabled).0
}

/// [`read_prose`] for a value declared XHTML that keeps its wrapper `<div>`, whose
/// `xml:base` [`XhtmlContent::base_within`] applies.
pub fn read_wrapped_prose(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
) -> XhtmlContent {
    let (prose, wrapper_base) =
        read_prose_in(reader, buf, limits, CData::Markup, XhtmlWrapper::Pending);
    XhtmlContent {
        value: prose.into_string(),
        wrapper_base,
    }
}

/// Reads a prose element and the `xml:base` of the `wrapper` it is to look for.
fn read_prose_in(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    cdata: CData,
    wrapper: XhtmlWrapper,
) -> (Prose, Option<String>) {
    let mut text = String::with_capacity(TEXT_BUFFER_CAPACITY);
    let mut prefix = MarkupPrefix::default();
    loop {
        buf.clear();
        match reader.read_event_into(buf) {
            event @ (Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)) => {
                prefix.push(&text, &event, cdata, limits.max_text_length);
                push_text_event(reader, &mut text, &event, limits.max_text_length);
            }
            event @ (Event::Start(_) | Event::Empty(_)) => {
                let child = event.into_owned();
                if prefix.cut {
                    reader.record_text_truncated(limits.max_text_length);
                }
                // Text ahead of the first child leaves no wrapper to find.
                let wrapper = if text.trim().is_empty() {
                    wrapper
                } else {
                    XhtmlWrapper::Disabled
                };
                let mut scan = XhtmlScan::new(wrapper, cdata);
                scan.keeps_wrapper = true;
                scan.start_with(prefix.markup.as_deref().unwrap_or(&text), prefix.cut);
                scan.step(reader, child, limits);
                let content = scan.read_rest(reader, buf, limits);
                let prose = Prose::Markup(content.value.replace('\0', ""));
                return (prose, content.wrapper_base);
            }
            Event::End(_) | Event::Eof => break,
            _ => {}
        }
    }
    (Prose::Text(text.trim().replace('\0', "")), None)
}

/// The text ahead of the first child as it reads inside markup, where references stay
/// references.
#[derive(Default)]
struct MarkupPrefix {
    /// Absent while it equals the decoded text.
    markup: Option<String>,
    /// Whether the text limit cut it; nothing may follow a cut.
    cut: bool,
}

impl MarkupPrefix {
    /// Takes `event` before its decoded form is appended to `text`.
    fn push(&mut self, text: &str, event: &Event<'_>, cdata: CData, max_len: usize) {
        match event {
            Event::GeneralRef(e) => {
                self.append(text, &format!("&{};", e.as_ref()), false, max_len);
            }
            Event::CData(e) if matches!(cdata, CData::Literal) => {
                for ch in e.as_ref().chars() {
                    let mut utf8 = [0; 4];
                    let unit: &str = match ch {
                        '&' => "&amp;",
                        '<' => "&lt;",
                        '>' => "&gt;",
                        other => other.encode_utf8(&mut utf8),
                    };
                    self.append(text, unit, false, max_len);
                }
            }
            Event::Text(e) if self.markup.is_some() => {
                self.append(text, e.as_ref(), true, max_len);
            }
            Event::CData(e) if self.markup.is_some() => {
                self.append(text, e.as_ref(), true, max_len);
            }
            Event::Text(e) => self.cut |= text.len() + e.as_ref().len() > max_len,
            Event::CData(e) => self.cut |= text.len() + e.as_ref().len() > max_len,
            _ => {}
        }
    }

    /// Appends `unit`, which may be cut at a char boundary only if it is `divisible`.
    fn append(&mut self, text: &str, unit: &str, divisible: bool, max_len: usize) {
        let markup = self.markup.get_or_insert_with(|| text.to_owned());
        if self.cut {
            return;
        }
        let room = max_len.saturating_sub(markup.len());
        if unit.len() <= room {
            markup.push_str(unit);
            return;
        }
        if divisible {
            let (kept, _) = unit.split_at(unit.floor_char_boundary(room));
            markup.push_str(kept);
        }
        self.cut = true;
    }
}

/// Read a prose element that is not sanitized: child elements contribute their
/// text, their markup is dropped and the text after them is kept.
///
/// Text nested beyond `limits.max_nesting_depth`, counted as in [`skip_element`],
/// is dropped and marks the feed as bozo without aborting the element.
pub fn read_prose_text(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
) -> String {
    read_element_text(reader, buf, limits, ChildText::Keep)
}

/// Appends the text that a text, CDATA or reference event stands for.
fn push_text_event(
    reader: &mut XmlReader<'_>,
    text: &mut String,
    event: &Event<'_>,
    max_len: usize,
) {
    match event {
        Event::Text(e) => push_bounded(reader, text, e.as_ref(), max_len),
        Event::CData(e) => push_bounded(reader, text, e.as_ref(), max_len),
        Event::GeneralRef(e) => {
            if let Some(ch) = decode_entity(e) {
                push_bounded(reader, text, ch.encode_utf8(&mut [0; 4]), max_len);
            } else {
                // Preserve the reference as written.
                let raw = format!("&{};", e.as_ref());
                push_bounded(reader, text, &raw, max_len);
            }
        }
        _ => {}
    }
}

/// Read a Dublin Core element as prose or as a value, according to its name.
pub fn read_dc_text(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    element: &str,
) -> String {
    match element {
        "title" | "description" | "rights" => read_prose(reader, buf, limits).into_string(),
        _ => read_text(reader, buf, limits),
    }
}

fn read_element_text(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    children: ChildText,
) -> String {
    let mut text = String::with_capacity(TEXT_BUFFER_CAPACITY);
    let mut child_depth: usize = 0;
    let mut collecting = true;

    loop {
        match reader.read_event_into(buf) {
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)
                if !collecting || child_depth > 0 && reader.depth() >= limits.max_nesting_depth => {
            }
            event @ (Event::Text(_) | Event::CData(_) | Event::GeneralRef(_)) => {
                push_text_event(reader, &mut text, &event, limits.max_text_length);
            }
            Event::Start(_) => {
                child_depth += 1;
                if reader.depth() >= limits.max_nesting_depth {
                    reader.record_excess_depth();
                }
            }
            Event::End(_) if child_depth > 0 => {
                child_depth -= 1;
                collecting = matches!(children, ChildText::Keep);
            }
            Event::End(_) | Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    text.trim().replace('\0', "")
}

/// Decode a numeric or predefined XML entity reference without allocating.
///
/// `None` means the reference is unknown or invalid (a bozo condition).
pub(super) fn decode_entity(e: &BytesRef<'_>) -> Option<char> {
    match e.resolve_char_ref() {
        Ok(Some(ch)) => Some(ch),
        // Not numeric: these are the only 5 predefined XML named entities.
        Ok(None) => match e.as_ref() {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        },
        Err(_) => None,
    }
}

/// The decoded value of an attribute, which never fails.
///
/// A value with a reference that XML rejects (a bare `&`, an unknown entity) keeps that
/// text literally and decodes the rest; the reader records the bozo reason.
pub fn attribute_value<'a>(attr: &'a Attribute<'_>) -> Cow<'a, str> {
    attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        .unwrap_or_else(|_| Cow::Owned(decode_leniently(&attr.value)))
}

fn decode_leniently(raw: &str) -> String {
    let normalized = raw.replace("\r\n", " ").replace(['\t', '\n', '\r'], " ");
    let mut parts = normalized.split('&');
    let mut value = String::with_capacity(normalized.len());
    value.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let reference = part
            .split_once(';')
            .and_then(|(name, rest)| Some((decode_entity(&BytesRef::new(name))?, rest)));
        if let Some((decoded, rest)) = reference {
            value.push(decoded);
            value.push_str(rest);
        } else {
            value.push('&');
            value.push_str(part);
        }
    }
    value
}

/// Appends as much of `s` as fits in `max_len` bytes, cut at a char boundary.
///
/// Text beyond the limit is dropped and recorded on `reader`, which marks the feed as bozo.
#[inline]
fn push_bounded(reader: &mut XmlReader<'_>, text: &mut String, s: &str, max_len: usize) {
    let room = max_len.saturating_sub(text.len());
    if s.len() <= room {
        text.push_str(s);
    } else {
        text.push_str(s.get(..s.floor_char_boundary(room)).unwrap_or_default());
        reader.record_text_truncated(max_len);
    }
}

/// Next event inside the current element; a self-closing one has none.
pub fn read_child_event<'b>(
    reader: &mut XmlReader<'_>,
    buf: &'b mut Vec<u8>,
    form: ElementForm,
) -> Event<'b> {
    if form.is_empty() {
        return Event::Eof;
    }
    reader.read_event_into(buf)
}

/// Whether an empty element must leave the value an earlier element set.
///
/// Deliberately unlike Python feedparser, which for most fields lets the empty
/// element win and so loses data.
pub fn keeps_earlier_value(text: &str, current: Option<&str>) -> bool {
    text.is_empty() && current.is_some_and(|value| !value.is_empty())
}

/// Skip unknown element and all its children (enforces nesting depth limits)
pub fn skip_element(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    current_depth: usize,
) -> Result<()> {
    let mut local_depth: usize = 1;

    loop {
        match reader.read_event_into(buf) {
            Event::Start(_) => {
                local_depth += 1;
                if current_depth + local_depth > limits.max_nesting_depth {
                    return Err(FeedError::InvalidFormat(format!(
                        "XML nesting depth exceeds maximum of {}",
                        limits.max_nesting_depth
                    )));
                }
            }
            Event::End(_) => {
                local_depth = local_depth.saturating_sub(1);
                if local_depth == 0 {
                    break;
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(())
}

/// Admits one more entry, or sets bozo and skips the entry element when
/// `limits.max_entries` is reached.
///
/// `depth` is the depth of the entry element itself. The caller's event loop owns the
/// matching decrement, so this helper takes it by value and never changes it.
pub fn admit_or_skip_entry(
    feed: &mut ParsedFeed,
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: usize,
) -> Result<bool> {
    if feed.admits_entry(limits) {
        return Ok(true);
    }
    skip_element(reader, buf, limits, depth)?;
    Ok(false)
}

/// Description for the "bozo" signal set when a GML geometry's coordinate
/// text is present and non-empty but its length doesn't cleanly divide by
/// the resolved `srsDimension` (#478).
const GML_DIMS_MISMATCH_BOZO: &str =
    "GML coordinate list length is not a multiple of resolved srsDimension";

/// Parse a `<georss:where>` element (`GeoRSS` GML profile) and return the
/// geometry it contains (or `None` if no recognized geometry was found)
/// together with the description of a coordinate-count/`srsDimension` mismatch
/// (see `GML_DIMS_MISMATCH_BOZO`), which the caller reports as bozo.
/// When an entity-resolution error already occurred while reading a
/// geometry's coordinate text, an odd resulting token count is attributed to
/// that error rather than a `srsDimension` mismatch — the two are
/// distinguishable defects and the description should name the real one.
///
/// Recognizes `gml:Point`/`gml:pos`, `gml:LineString`/`gml:posList`,
/// `gml:Polygon` wrapping `gml:exterior`/`gml:LinearRing`/`gml:posList`,
/// `gml:MultiSurface` wrapping `gml:surfaceMember`/`gml:Polygon`, and
/// `gml:Envelope`/`gml:lowerCorner`+`gml:upperCorner`. The `srsName` and
/// `srsDimension` attributes on the geometry element drive axis-order
/// normalization and 3D coordinate handling (see
/// [`georss::build_gml_geometry`] and [`georss::build_gml_envelope`]).
/// `srsDimension` belongs to GML's `SRSReferenceGroup`, so it is legal on
/// every geometry element and resolves to the nearest declaring ancestor of
/// the coordinate text: a value on `gml:pos`/`gml:posList` (or, for
/// `gml:Envelope`, on `gml:lowerCorner`/`gml:upperCorner`) wins over one on
/// an intermediate wrapper such as `gml:LinearRing`, which in turn wins over
/// the geometry root's.
/// Unrecognized nested elements are skipped tolerantly; malformed
/// coordinate text yields `None` without aborting the parse. The geometry is capped
/// at `limits.max_geo_points`.
///
/// `depth` must already account for the `<georss:where>` start tag itself,
/// per the depth-accounting convention used throughout this module (the
/// caller increments depth before dispatching).
pub fn parse_georss_where(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: usize,
) -> Result<(Option<GeoLocation>, Option<&'static str>)> {
    let mut geometry = None;
    let mut bozo_reason = None;

    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) => {
                let next_depth = depth + 1;
                check_depth(next_depth, limits.max_nesting_depth)?;

                if geometry.is_some() {
                    skip_element(reader, buf, limits, next_depth)?;
                } else if let Some((geo_type, end_tag, srs_name, dims)) =
                    gml_geometry_start(&e, limits)
                {
                    let entities = reader.unresolved_entities();
                    if geo_type == GeoType::Box {
                        let (corners, dims) = find_gml_envelope_corners(
                            reader, buf, limits, next_depth, &end_tag, dims,
                        )?;
                        let bozo = reader.unresolved_entities() != entities;
                        geometry = corners.and_then(|(lower, upper)| {
                            match georss::build_gml_envelope(srs_name, &lower, &upper, dims) {
                                Ok(geo) => geo,
                                // An entity-resolution error already reading the corner
                                // text (`bozo`) can itself produce an odd token count —
                                // don't misattribute that to a dims mismatch (#478 S1).
                                Err(georss::GmlDimsMismatch) if !bozo => {
                                    bozo_reason.get_or_insert(GML_DIMS_MISMATCH_BOZO);
                                    None
                                }
                                Err(georss::GmlDimsMismatch) => None,
                            }
                        });
                    } else {
                        let (coord_text, dims) =
                            find_gml_coord_text(reader, buf, limits, next_depth, &end_tag, dims)?;
                        let bozo = reader.unresolved_entities() != entities;
                        geometry = coord_text.and_then(|text| {
                            match georss::build_gml_geometry(geo_type, srs_name, &text, dims) {
                                Ok(geo) => geo,
                                Err(georss::GmlDimsMismatch) if !bozo => {
                                    bozo_reason.get_or_insert(GML_DIMS_MISMATCH_BOZO);
                                    None
                                }
                                Err(georss::GmlDimsMismatch) => None,
                            }
                        });
                    }
                } else {
                    skip_element(reader, buf, limits, next_depth)?;
                }
            }
            Event::End(e) if e.local_name().as_ref() == "where" => break,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    let geometry = geometry.and_then(|geo| georss::cap_points(geo, limits.max_geo_points));
    Ok((geometry, bozo_reason))
}

/// Extract the geometry type, matching end-tag local name, `srsName`, and
/// `srsDimension` (default `2`; non-numeric or out-of-range falls back to
/// `2`, see [`gml_srs_dimension`]) from a
/// `<gml:Point>`/`<gml:LineString>`/`<gml:Polygon>` start tag. Attribute
/// names are matched case-insensitively (real-world feeds vary), and
/// `srsName` is trimmed (XML attribute-value normalization of a
/// line-wrapped attribute does not strip leading/trailing whitespace).
/// Returns `None` for any other element (the caller should skip it).
fn gml_geometry_start(
    start: &BytesStart<'_>,
    limits: &ParserLimits,
) -> Option<(GeoType, Vec<u8>, Option<String>, usize)> {
    let name = start.name();
    let local = is_gml_tag(name.as_ref().as_bytes())?;
    let geo_type = match local {
        "Point" => GeoType::Point,
        "LineString" => GeoType::Line,
        "Polygon" | "MultiSurface" => GeoType::Polygon,
        "Envelope" => GeoType::Box,
        _ => return None,
    };

    let srs_name = gml_attr(start, "srsName", limits.max_attribute_length)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let dims = gml_srs_dimension(start, limits, 2);

    Some((geo_type, local.as_bytes().to_vec(), srs_name, dims))
}

/// Read an attribute's normalized value by case-insensitive key match.
fn gml_attr(start: &BytesStart<'_>, key: &str, max_len: usize) -> Option<String> {
    start
        .attributes()
        .flatten()
        .find(|a| a.key.as_ref().eq_ignore_ascii_case(key))
        .filter(|a| a.value.len() <= max_len)
        .map(|a| attribute_value(&a).into_owned())
}

/// Read `srsDimension` from a GML element, falling back to `inherited` when
/// absent *or* when present but not `2`/`3` — the only two dimensionalities
/// this crate's `GeoLocation` can represent. Without this clamp, a
/// syntactically valid but out-of-range override (e.g. `srsDimension="0"`)
/// would silently replace a correct inherited value instead of being
/// rejected, corrupting coordinates that `srsDimension` was never meant to
/// affect.
fn gml_srs_dimension(start: &BytesStart<'_>, limits: &ParserLimits, inherited: usize) -> usize {
    gml_attr(start, "srsDimension", limits.max_attribute_length)
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|d| (2..=3).contains(d))
        .unwrap_or(inherited)
}

/// Coordinate text (if found) and the resolved `srsDimension`.
type GmlCoordText = (Option<String>, usize);

/// Recursively search a GML geometry subtree for the first `gml:pos` or
/// `gml:posList` element, transparently descending through wrapper
/// elements (e.g. `gml:exterior`/`gml:LinearRing`) or skipping unrecognized
/// nested content. Consumes events up through the matching `end_tag` close
/// tag, so the caller's depth accounting stays balanced. Returns the
/// coordinate text (if found) and the resolved `srsDimension`.
///
/// Per the GML spec, `srsDimension` may be specified on `gml:pos`/
/// `gml:posList` themselves rather than only on the geometry root element —
/// a common real-world placement. A dimension found on the matched element
/// takes precedence over `root_dims` (the value read from the geometry root
/// start tag).
///
/// For `gml:MultiSurface`, this only returns the first `gml:surfaceMember`
/// with parseable coordinates — `GeoLocation` has no multi-geometry slot, so
/// subsequent members are parsed (to keep depth accounting balanced) but
/// their coordinates are discarded.
fn find_gml_coord_text(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: usize,
    end_tag: &[u8],
    root_dims: usize,
) -> Result<GmlCoordText> {
    let mut found = None;
    let mut dims = root_dims;

    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) => {
                let next_depth = depth + 1;
                check_depth(next_depth, limits.max_nesting_depth)?;
                let local = is_gml_tag(e.name().as_ref().as_bytes()).map(str::to_owned);
                // srsDimension is legal on any GML element (e.g. LinearRing,
                // Polygon under surfaceMember), not just pos/posList.
                let elem_dims = gml_srs_dimension(&e, limits, dims);

                if found.is_none() && matches!(local.as_deref(), Some("pos" | "posList")) {
                    let text = read_text(reader, buf, limits);
                    found = Some(text);
                    dims = elem_dims;
                } else if let Some(local) = local {
                    let (inner, inner_dims) = find_gml_coord_text(
                        reader,
                        buf,
                        limits,
                        next_depth,
                        local.as_bytes(),
                        elem_dims,
                    )?;
                    // Invariant: dims changes only alongside found going
                    // None -> Some; an unsuccessful subtree (inner is None)
                    // must not leak its own srsDimension into the caller's
                    // dims, or it corrupts a later, unrelated sibling.
                    if found.is_none()
                        && let Some(text) = inner
                    {
                        found = Some(text);
                        dims = inner_dims;
                    }
                } else {
                    skip_element(reader, buf, limits, next_depth)?;
                }
            }
            Event::End(e) if e.local_name().as_ref().as_bytes() == end_tag => break,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    Ok((found, dims))
}

/// `(lower_corner, upper_corner)` raw coordinate text and the resolved `srsDimension`.
type EnvelopeCorners = (Option<(String, String)>, usize);

/// Search a `gml:Envelope` subtree for its `gml:lowerCorner` and
/// `gml:upperCorner` children, returning their raw coordinate text together
/// with the resolved `srsDimension`. Unrecognized nested content is skipped
/// tolerantly. Consumes events up through the matching `end_tag` close tag,
/// so the caller's depth accounting stays balanced. Returns `(None, _, _)`
/// if either corner is missing; malformed corner text is validated later by
/// [`georss::build_gml_envelope`].
///
/// Per the GML spec, `srsDimension` may be specified on `gml:lowerCorner`/
/// `gml:upperCorner` themselves rather than only on the `gml:Envelope` root
/// — a common real-world placement. A dimension found on either corner
/// element takes precedence over `root_dims` (the value read from the
/// `gml:Envelope` start tag).
fn find_gml_envelope_corners(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: usize,
    end_tag: &[u8],
    root_dims: usize,
) -> Result<EnvelopeCorners> {
    let mut lower = None;
    let mut upper = None;
    let mut dims = root_dims;

    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) => {
                let next_depth = depth + 1;
                check_depth(next_depth, limits.max_nesting_depth)?;
                let name = e.name();
                let local = is_gml_tag(name.as_ref().as_bytes());
                let corner_dims = gml_srs_dimension(&e, limits, dims);

                match local {
                    Some("lowerCorner") if lower.is_none() => {
                        dims = corner_dims;
                        let text = read_text(reader, buf, limits);
                        lower = Some(text);
                    }
                    Some("upperCorner") if upper.is_none() => {
                        dims = corner_dims;
                        let text = read_text(reader, buf, limits);
                        upper = Some(text);
                    }
                    _ => skip_element(reader, buf, limits, next_depth)?,
                }
            }
            Event::End(e) if e.local_name().as_ref().as_bytes() == end_tag => break,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    Ok((lower.zip(upper), dims))
}

/// Read xhtml content from the current element, per RFC 4287 §3.1.1.3.
///
/// The element is consumed up to its own end tag. The `<div>` wrapper is stripped
/// and the markup inside it is serialized back to a string. When the content is not
/// exactly one `<div>` (text or elements before or after it, or another element in
/// its place), everything is kept, wrapper included. That, and an absent wrapper,
/// are recorded on `reader`, which marks the feed as bozo. On unreadable markup
/// whatever was collected so far is returned.
///
/// Limits apply while reading. Content beyond `limits.max_text_length` is cut at a char
/// boundary and recorded on `reader`; once the budget is spent the rest is discarded
/// unwritten. An element at or below `limits.max_nesting_depth` is dropped with its
/// content and recorded on `reader`.
///
/// The reader's own event buffer still holds one whole text node, which the input size
/// bounds, as on every read path.
pub fn read_xhtml_content(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
) -> XhtmlContent {
    XhtmlScan::new(XhtmlWrapper::Pending, CData::Literal).read_rest(reader, buf, limits)
}

/// The value of an xhtml construct, without its wrapper `<div>`.
pub struct XhtmlContent {
    /// The serialized markup.
    pub value: String,
    /// The `xml:base` of the wrapper, which the value no longer carries.
    wrapper_base: Option<String>,
}

impl XhtmlContent {
    /// The base of the value, read where `base` is in effect.
    pub fn base_within(&self, base: &BaseUrlContext) -> Option<String> {
        let wrapped = self.wrapper_base.as_ref().map(|w| base.child_with_base(w));
        wrapped.as_ref().unwrap_or(base).base().map(String::from)
    }
}

/// State of one xhtml construct while it is read and serialized.
struct XhtmlScan {
    cdata: CData,
    /// Whether the text limit cut the output, possibly inside a tag or a reference.
    cut: bool,
    writer: quick_xml::Writer<Vec<u8>>,
    wrapper: XhtmlWrapper,
    /// Whether the wrapper stays in the value and may be absent.
    keeps_wrapper: bool,
    /// The `xml:base` of the wrapper.
    wrapper_base: Option<String>,
    depth: usize,
    open_voids: Vec<usize>,
    /// Level of the element whose content is dropped for exceeding the nesting limit.
    dropped_from: Option<usize>,
}

impl XhtmlScan {
    fn new(wrapper: XhtmlWrapper, cdata: CData) -> Self {
        Self {
            cdata,
            writer: quick_xml::Writer::new(Vec::with_capacity(TEXT_BUFFER_CAPACITY)),
            wrapper,
            keeps_wrapper: false,
            wrapper_base: None,
            depth: 0,
            open_voids: Vec::new(),
            dropped_from: None,
            cut: false,
        }
    }

    /// Reads up to the end tag of the current element and returns the serialized value.
    fn read_rest(
        mut self,
        reader: &mut XmlReader<'_>,
        buf: &mut Vec<u8>,
        limits: &ParserLimits,
    ) -> XhtmlContent {
        loop {
            buf.clear();
            match reader.read_event_into(buf) {
                Event::End(_) if self.depth == 0 => break,
                Event::Eof if reader.ended_by_error() => {
                    if matches!(self.wrapper, XhtmlWrapper::Pending) {
                        return XhtmlContent {
                            value: String::new(),
                            wrapper_base: None,
                        };
                    }
                    break;
                }
                Event::Eof => break,
                event => self.step(reader, event, limits),
            }
        }
        let wrapped = matches!(
            self.wrapper,
            XhtmlWrapper::Open(_) | XhtmlWrapper::Closed(_)
        );
        XhtmlContent {
            value: finish_xhtml(
                reader,
                self.writer.into_inner(),
                if self.keeps_wrapper {
                    &XhtmlWrapper::Disabled
                } else {
                    &self.wrapper
                },
                limits.max_text_length,
                self.cut,
            ),
            wrapper_base: self.wrapper_base.filter(|_| wrapped),
        }
    }

    /// Puts the `prefix` that preceded the first child at the start of the output.
    /// Nothing more is written after a `cut` one.
    fn start_with(&mut self, prefix: &str, cut: bool) {
        self.writer.get_mut().extend_from_slice(prefix.as_bytes());
        if cut {
            self.cut = true;
            self.dropped_from = Some(0);
        }
    }

    fn step(&mut self, reader: &mut XmlReader<'_>, event: Event<'_>, limits: &ParserLimits) {
        let before = self.writer.get_ref().len();
        let level = self.depth;
        let is_end = matches!(event, Event::End(_));
        if matches!(event, Event::Start(_))
            && self.dropped_from.is_none()
            && reader.depth() >= limits.max_nesting_depth
        {
            reader.record_excess_depth();
            self.dropped_from = Some(level + 1);
        }
        let dropping = self.dropped_from.is_some();
        let output = xhtml_output_event(event, &mut self.depth, &mut self.open_voids);
        if is_end && self.dropped_from == Some(level) {
            self.dropped_from = None;
        }
        if let Some(event) = output {
            if level == 0 {
                self.wrapper.see_top_level(&event);
                if let (
                    XhtmlWrapper::Opening | XhtmlWrapper::SelfClosed,
                    Event::Start(div) | Event::Empty(div),
                ) = (&self.wrapper, &event)
                {
                    self.wrapper_base = extract_xml_base(div, limits.max_attribute_length);
                }
            }
            if !dropping {
                self.write(reader, event, limits.max_text_length);
            }
        }
        self.wrapper.mark(
            before,
            self.writer.get_ref().len(),
            is_end && self.depth == 0,
        );
    }

    fn write(&mut self, reader: &mut XmlReader<'_>, event: Event<'_>, max_len: usize) {
        let stripped = if self.keeps_wrapper {
            0
        } else {
            self.wrapper.content_start()
        };
        let kept = self.writer.get_ref().len().saturating_sub(stripped);
        let event = match (event, self.cdata) {
            (Event::CData(data), CData::Markup) => {
                Event::Text(BytesText::from_escaped(data.into_inner()))
            }
            (event, _) => event,
        };
        if write_xhtml_event(&mut self.writer, event, max_len.saturating_sub(kept)) {
            reader.record_text_truncated(max_len);
            self.cut = true;
        }
    }
}

/// Progress in finding the single `<div>` that wraps an xhtml construct.
enum XhtmlWrapper {
    /// Nothing but whitespace and comments so far.
    Pending,
    /// The wrapper's start tag is about to be written.
    Opening,
    /// Inside the wrapper, whose content starts at this output offset.
    Open(usize),
    /// A self-closed wrapper is about to be written.
    SelfClosed,
    /// The wrapper's content spans this output range.
    Closed(Range<usize>),
    /// Something stands outside the wrapper, or there is none.
    Broken,
    /// The construct has no wrapper to look for.
    Disabled,
}

impl XhtmlWrapper {
    /// Output offset where the wrapper's content starts, `0` while there is none.
    const fn content_start(&self) -> usize {
        match self {
            Self::Open(start) => *start,
            Self::Closed(inner) => inner.start,
            _ => 0,
        }
    }

    /// Updates the state for an event that is a direct child of the construct.
    fn see_top_level(&mut self, event: &Event<'_>) {
        if matches!(self, Self::Disabled) {
            return;
        }
        let is_div = |e: &BytesStart<'_>| e.local_name().as_ref() == "div";
        *self = match event {
            Event::Comment(_) | Event::PI(_) | Event::Decl(_) | Event::DocType(_) => return,
            Event::Text(text) if text.trim().is_empty() => return,
            Event::GeneralRef(r) if decode_entity(r).is_some_and(char::is_whitespace) => return,
            Event::CData(data) if data.as_ref().trim().is_empty() => return,
            Event::Start(e) if matches!(self, Self::Pending) && is_div(e) => Self::Opening,
            Event::Empty(e) if matches!(self, Self::Pending) && is_div(e) => Self::SelfClosed,
            _ => Self::Broken,
        };
    }

    /// Records output offsets once the event spanning `before..after` is written.
    const fn mark(&mut self, before: usize, after: usize, closes_top_level: bool) {
        *self = match *self {
            Self::Opening => Self::Open(after),
            Self::SelfClosed => Self::Closed(after..after),
            Self::Open(start) if closes_top_level => Self::Closed(start..before),
            _ => return,
        };
    }
}

/// HTML elements that never have content or an end tag.
const VOID_ELEMENTS: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn is_void_element(element: &BytesStart<'_>) -> bool {
    let name = element.local_name();
    VOID_ELEMENTS
        .iter()
        .any(|void| name.as_ref().eq_ignore_ascii_case(void))
}

/// Tracks the nesting depth and maps `event` to what is written for it.
///
/// An open void element is written as an empty tag and its end tag (real or
/// synthesized by the reader) yields `None`, so it is written exactly once.
fn xhtml_output_event<'a>(
    event: Event<'a>,
    depth: &mut usize,
    open_voids: &mut Vec<usize>,
) -> Option<Event<'a>> {
    match event {
        Event::Start(e) => {
            *depth += 1;
            if is_void_element(&e) {
                open_voids.push(*depth);
                Some(Event::Empty(e))
            } else {
                Some(Event::Start(e))
            }
        }
        Event::End(e) => {
            let level = *depth;
            *depth = level.saturating_sub(1);
            if open_voids.last() == Some(&level) {
                open_voids.pop();
                None
            } else {
                Some(Event::End(e))
            }
        }
        other => Some(other),
    }
}

/// Appends `event` to the serialized xhtml while at most `room` more content bytes fit.
///
/// Text and CDATA are cut at a char boundary to what is left of `room`. Returns whether
/// content was discarded because the budget ran out.
fn write_xhtml_event(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    event: Event<'_>,
    room: usize,
) -> bool {
    if room == 0 {
        return discards_content(&event);
    }
    match event {
        // #316: &apos; and &quot; must decode to literal characters.
        // &amp;, &lt;, &gt; must remain escaped in HTML output.
        // All other entity refs are re-emitted verbatim.
        Event::GeneralRef(e) => {
            let inner = writer.get_mut();
            match e.as_ref() {
                "apos" => inner.push(b'\''),
                "quot" => inner.push(b'"'),
                name => {
                    inner.push(b'&');
                    inner.extend_from_slice(name.as_bytes());
                    inner.push(b';');
                }
            }
        }
        Event::PI(_) | Event::Decl(_) | Event::DocType(_) => {}
        Event::Text(text) => {
            let raw: &str = text.as_ref();
            let kept = raw.get(..raw.floor_char_boundary(room)).unwrap_or_default();
            writer.get_mut().extend_from_slice(kept.as_bytes());
            return kept.len() < raw.len();
        }
        Event::CData(data) => {
            let raw: &str = data.as_ref();
            let kept = raw.get(..raw.floor_char_boundary(room)).unwrap_or_default();
            let inner = writer.get_mut();
            for ch in kept.chars() {
                match ch {
                    '&' => inner.extend_from_slice(b"&amp;"),
                    '<' => inner.extend_from_slice(b"&lt;"),
                    '>' => inner.extend_from_slice(b"&gt;"),
                    other => inner.extend_from_slice(other.encode_utf8(&mut [0; 4]).as_bytes()),
                }
            }
            return kept.len() < raw.len();
        }
        // A self-closed non-void element would otherwise swallow the following siblings
        // once the markup is parsed as HTML.
        Event::Empty(element) if !is_void_element(&element) => {
            let end = quick_xml::events::BytesEnd::new(element.name().as_ref().to_owned());
            // Writing into a `Vec` cannot fail.
            let _ = writer.write_event(Event::Start(element));
            let _ = writer.write_event(Event::End(end));
        }
        // Writing into a `Vec` cannot fail.
        other => {
            let _ = writer.write_event(other);
        }
    }
    false
}

/// Whether dropping `event` loses markup or text, not just whitespace or an end tag.
fn discards_content(event: &Event<'_>) -> bool {
    match event {
        Event::Start(_) | Event::Empty(_) | Event::GeneralRef(_) => true,
        Event::Text(text) => !text.trim().is_empty(),
        Event::CData(data) => !data.as_ref().trim().is_empty(),
        _ => false,
    }
}

/// Removes a tag or a reference that a cut left unterminated at the end of `markup`.
fn drop_partial_markup(markup: &mut String) {
    let tag = markup.rfind('<').filter(|&at| {
        let rest = &markup.as_bytes()[at + 1..];
        !rest.contains(&b'>')
            && rest
                .first()
                .is_none_or(|b| b.is_ascii_alphabetic() || matches!(b, b'/' | b'!' | b'?'))
    });
    if let Some(at) = tag {
        markup.truncate(at);
    }
    let reference = markup.rfind('&').filter(|&at| {
        markup.as_bytes()[at + 1..]
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'#')
    });
    if let Some(at) = reference {
        markup.truncate(at);
    }
}

/// Strips the wrapper, records a broken or absent one and bounds the result.
fn finish_xhtml(
    reader: &mut XmlReader<'_>,
    mut output: Vec<u8>,
    wrapper: &XhtmlWrapper,
    max_len: usize,
    mut cut: bool,
) -> String {
    match wrapper {
        XhtmlWrapper::Closed(inner) => {
            output.truncate(inner.end);
            output.drain(..inner.start);
        }
        // The document ended inside the wrapper.
        XhtmlWrapper::Open(start) => {
            output.drain(..*start);
        }
        XhtmlWrapper::Pending => {
            reader.record_missing_xhtml_div();
            output.clear();
        }
        XhtmlWrapper::Disabled => {}
        XhtmlWrapper::Broken | XhtmlWrapper::Opening | XhtmlWrapper::SelfClosed => {
            reader.record_missing_xhtml_div();
        }
    }

    let mut result = String::from_utf8_lossy_owned(output);
    if result.len() > max_len {
        result.truncate(result.floor_char_boundary(max_len));
        reader.record_text_truncated(max_len);
        cut = true;
    }
    if cut {
        drop_partial_markup(&mut result);
    }
    result.truncate(result.trim_end().len());
    result.drain(..result.len() - result.trim_start().len());
    result.shrink_to_fit();
    result
}

/// Text of the current item element.
///
/// A self-closing element yields empty text without reading, so `<x/>` and `<x></x>`
/// give the same result and the following sibling is left in place.
pub fn read_item_text(xml: &mut XmlCtx, form: ElementForm) -> String {
    if form.is_empty() {
        return String::new();
    }
    read_text(xml.reader, xml.buf, xml.limits)
}

/// [`read_item_text`] for a prose element that is sanitized after parsing.
pub fn read_item_prose(xml: &mut XmlCtx, form: ElementForm) -> Prose {
    if form.is_empty() {
        return Prose::Text(String::new());
    }
    read_prose(xml.reader, xml.buf, xml.limits)
}

/// The construct of a value whose element declares no type.
pub fn guessed_construct(value: String, base: Option<&str>) -> TextConstruct {
    guessed_prose_construct(Prose::Text(value), None, base)
}

/// [`guessed_construct`] for prose read from an element, with what is in effect there.
pub fn guessed_prose_construct(
    prose: Prose,
    language: Option<&str>,
    base: Option<&str>,
) -> TextConstruct {
    let (value, content_type) = prose.typed_guessed();
    TextConstruct {
        value,
        content_type,
        language: language.map(Into::into),
        base: base.map(Url::from),
        origin: TypeOrigin::Guessed,
    }
}

/// Which fields of a channel `<image>` a format defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFields {
    /// RSS 1.0: `url`, `title` and `link`.
    Rdf,
    /// RSS 0.9x and 2.0: also `width`, `height` and `description`.
    Rss,
}

/// A channel `<image>` with the bases of its HTML values.
pub struct ChannelImage {
    image: Image,
    /// Whether `<url>` carried text, which a blanked `image.url` no longer shows.
    has_url: bool,
    title_base: Option<String>,
    description_base: Option<String>,
}

impl ChannelImage {
    /// Makes this the image of `feed`, unless its blank URL would replace one that is not.
    pub fn store_in(self, feed: &mut FeedMeta) {
        let Self {
            image,
            has_url: _,
            title_base,
            description_base,
        } = self;
        if !image
            .url
            .may_replace(feed.image.as_ref().map(|kept| &kept.url))
        {
            return;
        }
        let title = image.title.as_deref().unwrap_or_default();
        feed.bases
            .set(FeedField::ImageTitle, title, title_base.as_deref());
        let description = image.description.as_deref().unwrap_or_default();
        feed.bases.set(
            FeedField::ImageDescription,
            description,
            description_base.as_deref(),
        );
        feed.image = Some(image);
    }
}

/// Reads the children of a channel `<image>` through its end tag.
///
/// An image without a `url` is `None`, not an error: the end tag is consumed by then, so
/// error recovery would skip past the next one.
pub fn read_image(
    xml: &mut XmlCtx,
    depth: &mut usize,
    base: &BaseUrlContext,
    fields: ImageFields,
) -> Result<Option<ChannelImage>> {
    let mut channel = ChannelImage {
        image: Image::new(Url::default()),
        has_url: false,
        title_base: None,
        description_base: None,
    };
    loop {
        match xml.reader.read_event_into(xml.buf) {
            ref event if let Some((element, form)) = open_tag(event) => {
                *depth += 1;
                check_depth(*depth, xml.limits.max_nesting_depth)?;
                if !form.is_empty() {
                    let element_base = scoped_base(base, element, xml.limits.max_attribute_length);
                    let child = ImageChild::of(element.local_name().as_ref(), fields);
                    read_image_child(xml, child, &element_base, *depth, &mut channel)?;
                }
                *depth = depth.saturating_sub(1);
            }
            Event::End(e) if e.local_name().as_ref() == "image" => break,
            Event::Eof => break,
            _ => {}
        }
        xml.buf.clear();
    }
    Ok(channel.has_url.then_some(channel))
}

/// A child of a channel `<image>`, as far as its format reads it.
#[derive(Clone, Copy)]
enum ImageChild {
    Url,
    Title,
    Link,
    Width,
    Height,
    Description,
    Unread,
}

impl ImageChild {
    fn of(name: &str, fields: ImageFields) -> Self {
        let sized = fields == ImageFields::Rss;
        match name {
            "url" => Self::Url,
            "title" => Self::Title,
            "link" => Self::Link,
            "width" if sized => Self::Width,
            "height" if sized => Self::Height,
            "description" if sized => Self::Description,
            _ => Self::Unread,
        }
    }
}

/// Reads one child of an `<image>` into its field, consuming it.
fn read_image_child(
    xml: &mut XmlCtx,
    child: ImageChild,
    base: &BaseUrlContext,
    depth: usize,
    channel: &mut ChannelImage,
) -> Result<()> {
    let XmlCtx {
        reader,
        buf,
        limits,
    } = xml;
    let image = &mut channel.image;
    match child {
        ImageChild::Url => {
            let url = base.resolve_reference_or_keep(read_text(reader, buf, limits));
            channel.has_url |= !url.is_empty();
            let url = Url::new(url);
            if url.may_replace(Some(&image.url)) {
                image.url = url;
            }
        }
        ImageChild::Title => {
            image.title = Some(read_prose(reader, buf, limits).into_string());
            channel.title_base = base.base().map(String::from);
        }
        ImageChild::Link => {
            let text = read_text(reader, buf, limits);
            Url::new(base.resolve_reference_or_keep(text)).store_in(&mut image.link);
        }
        ImageChild::Width => {
            image.width = read_text(reader, buf, limits).parse().ok().or(image.width);
        }
        ImageChild::Height => {
            image.height = read_text(reader, buf, limits).parse().ok().or(image.height);
        }
        ImageChild::Description => {
            image.description = Some(read_prose(reader, buf, limits).into_string());
            channel.description_base = base.base().map(String::from);
        }
        ImageChild::Unread => skip_element(reader, buf, limits, depth)?,
    }
    Ok(())
}

/// Gives `base` to the channel's text constructs that record none, such as an iTunes or
/// Dublin Core fallback, so that relative URLs in their HTML can be resolved.
pub fn inherit_feed_base(meta: &mut FeedMeta, base: Option<&str>) {
    meta.bases.inherit(base);
    inherit_base(
        [
            &mut meta.title_detail,
            &mut meta.subtitle_detail,
            &mut meta.summary_detail,
            &mut meta.rights_detail,
        ],
        base,
    );
}

/// [`inherit_feed_base`] for the text constructs and content blocks of an entry.
pub fn inherit_entry_base(entry: &mut Entry, base: Option<&str>) {
    entry.bases.inherit(base);
    inherit_base(
        [
            &mut entry.title_detail,
            &mut entry.subtitle_detail,
            &mut entry.summary_detail,
            &mut entry.rights_detail,
        ],
        base,
    );
    let Some(base) = base else {
        return;
    };
    for content in &mut entry.content {
        content.base.get_or_insert_with(|| base.into());
    }
}

fn inherit_base(details: [&mut Option<TextConstruct>; 4], base: Option<&str>) {
    let Some(base) = base else {
        return;
    };
    for detail in details.into_iter().flatten() {
        detail.base.get_or_insert_with(|| base.into());
    }
}

/// The trimmed, non-empty terms of a comma-separated keyword list.
pub fn keywords(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty())
}

/// Appends `tag` unless one with the same term, scheme and label exists.
pub fn push_tag(tags: &mut Vec<Tag>, tag: Tag, max_tags: usize) {
    let known = tags
        .iter()
        .any(|t| t.term == tag.term && t.scheme == tag.scheme && t.label == tag.label);
    if !known {
        tags.try_push_limited(tag, max_tags);
    }
}

/// Get or create the feed-level iTunes metadata block.
#[inline]
pub fn itunes_feed_meta(feed: &mut FeedMeta) -> &mut ItunesFeedMeta {
    feed.itunes
        .get_or_insert_with(|| Box::new(ItunesFeedMeta::default()))
}

/// Get or create the entry-level iTunes metadata block.
#[inline]
pub fn itunes_entry_meta(entry: &mut Entry) -> &mut ItunesEntryMeta {
    entry
        .itunes
        .get_or_insert_with(|| Box::new(ItunesEntryMeta::default()))
}

/// Get or create the feed-level Podcast 2.0 metadata block.
#[inline]
pub fn podcast_feed_meta(feed: &mut FeedMeta) -> &mut PodcastMeta {
    feed.podcast
        .get_or_insert_with(|| Box::new(PodcastMeta::default()))
}

/// Find an attribute value by key in a collected `(key, value)` attribute slice.
#[inline]
pub fn find_attribute<'a>(attrs: &'a [(Vec<u8>, String)], key: &[u8]) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k.as_slice() == key)
        .map(|(_, v)| v.as_str())
}

/// Build a `media:thumbnail` value from its collected attributes.
///
/// Returns `None` when the `url` attribute is missing or empty, matching the
/// `if !url.is_empty()` guard used at every call site.
pub fn build_media_thumbnail(
    attrs: &[(Vec<u8>, String)],
    limits: &ParserLimits,
) -> Option<MediaThumbnail> {
    let url = find_attribute(attrs, b"url")
        .map_or_default(|v| truncate_to_length(v, limits.max_attribute_length));
    if url.is_empty() {
        return None;
    }
    Some(MediaThumbnail {
        url: url.into(),
        width: find_attribute(attrs, b"width").map(str::to_owned),
        height: find_attribute(attrs, b"height").map(str::to_owned),
        time: find_attribute(attrs, b"time").map(str::to_owned),
    })
}

/// Build a `media:content` value from its collected attributes.
///
/// Returns `None` when the `url` attribute is missing or empty, matching the
/// `if !url.is_empty()` guard used at every call site.
pub fn build_media_content(
    attrs: &[(Vec<u8>, String)],
    limits: &ParserLimits,
) -> Option<MediaContent> {
    let url = find_attribute(attrs, b"url")
        .map_or_default(|v| truncate_to_length(v, limits.max_attribute_length));
    if url.is_empty() {
        return None;
    }
    Some(MediaContent {
        url: url.into(),
        content_type: find_attribute(attrs, b"type")
            .map(|v| truncate_to_length(v, limits.max_attribute_length))
            .map(Into::into),
        medium: find_attribute(attrs, b"medium")
            .map(|v| truncate_to_length(v, limits.max_attribute_length)),
        filesize: find_attribute(attrs, b"fileSize").map(str::to_owned),
        duration: find_attribute(attrs, b"duration").map(str::to_owned),
        width: find_attribute(attrs, b"width").map(str::to_owned),
        height: find_attribute(attrs, b"height").map(str::to_owned),
        bitrate: find_attribute(attrs, b"bitrate").map(str::to_owned),
        lang: find_attribute(attrs, b"lang").map(str::to_owned),
        channels: find_attribute(attrs, b"channels").map(str::to_owned),
        codec: find_attribute(attrs, b"codec").map(str::to_owned),
        expression: find_attribute(attrs, b"expression").map(str::to_owned),
        isdefault: find_attribute(attrs, b"isDefault").map(str::to_owned),
        samplingrate: find_attribute(attrs, b"samplingrate").map(str::to_owned),
        framerate: find_attribute(attrs, b"framerate").map(str::to_owned),
    })
}

/// Skip to end of specified element (for attribute-only elements like `<link>`)
pub fn skip_to_end(reader: &mut XmlReader<'_>, buf: &mut Vec<u8>, tag: &[u8]) {
    loop {
        match reader.read_event_into(buf) {
            Event::End(e) if e.local_name().as_ref().as_bytes() == tag => break,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
}

/// Drain the reader to the closing tag matching `tag` (fully-qualified name,
/// including any namespace prefix), or `Eof`.
///
/// Used to resynchronize the reader after a field-level parse error is caught
/// and swallowed as bozo instead of propagated: without draining, any
/// leftover children of the failing element (e.g. `<textInput>`'s own
/// `<title>`) would be read by the *parent* loop next and could be
/// misdispatched as if they were siblings of the failing element, silently
/// corrupting unrelated fields.
///
/// Tracks nesting via `Start`/`End` events that match `tag` by name, so a
/// same-named descendant (e.g. `<textInput>` containing another `<textInput>`)
/// does not stop the drain at its inner closing tag. This is a strict
/// improvement over a naive first-match search, not a total fix: if the
/// original error occurred *inside* an already-open same-named descendant
/// whose own `Start` this function never observed (it only starts counting
/// from its own entry point), the nesting count can still be off by one. That
/// residual case is narrow enough (an error nested inside a self-nesting
/// container, which is itself rare in real-world feeds) to accept rather than
/// chase further.
pub fn skip_to_end_qualified(reader: &mut XmlReader<'_>, buf: &mut Vec<u8>, tag: &[u8]) {
    let mut nested: u32 = 0;
    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) if e.name().as_ref().as_bytes() == tag => nested += 1,
            Event::End(e) if e.name().as_ref().as_bytes() == tag => {
                if nested == 0 {
                    break;
                }
                nested -= 1;
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
}

/// How an element was opened in the source document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementForm {
    /// `<tag>`, followed by content and an end tag.
    Start,
    /// Self-closed `<tag/>`.
    Empty,
}

impl ElementForm {
    /// Returns `true` for a self-closed element, which has no content to read.
    pub const fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }
}

/// Returns the element and its form if `event` opens one.
pub const fn open_tag<'e, 'a>(event: &'e Event<'a>) -> Option<(&'e BytesStart<'a>, ElementForm)> {
    match event {
        Event::Start(element) => Some((element, ElementForm::Start)),
        Event::Empty(element) => Some((element, ElementForm::Empty)),
        _ => None,
    }
}

/// Reads events until the first start tag has been consumed, leaving `reader` inside it.
#[cfg(test)]
pub(super) fn advance_past_start(reader: &mut XmlReader<'_>, buf: &mut Vec<u8>) {
    loop {
        match reader.read_event_into(buf) {
            Event::Start(_) => break,
            Event::Eof => panic!("Unexpected EOF"),
            _ => {}
        }
        buf.clear();
    }
    buf.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_cut_off_by_end_of_input_keeps_what_was_read() -> Result<()> {
        let image = "<image><url>http://a.example/i.png</url><title>logo</title>";
        let rss = format!(r#"<rss version="2.0"><channel>{image}"#);
        let rdf = format!(
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
            xmlns="http://purl.org/rss/1.0/">{image}"#
        );
        for xml in [rss, rdf] {
            let feed = crate::parse(xml.as_bytes())?;
            assert!(feed.bozo, "{xml}");
            let read = feed.feed.image.as_ref();
            assert_eq!(
                read.map(|i| (i.url.as_str(), i.title.as_deref())),
                Some(("http://a.example/i.png", Some("logo"))),
                "{xml}"
            );
        }
        Ok(())
    }
    use std::assert_matches;

    #[test]
    fn test_read_text_basic() {
        let xml = b"<title>Test Title</title>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        // Skip to after the start tag
        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "Test Title");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_read_text_exceeds_limit() {
        let xml = b"<title>This is a very long title</title>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits {
            max_text_length: 10,
            ..ParserLimits::default()
        };

        // Skip to after the start tag
        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "This is a");
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        assert!(feed.bozo);
        assert_eq!(
            feed.bozo_exception.as_deref(),
            Some("Text field exceeds maximum length of 10 bytes")
        );
    }

    #[test]
    fn test_read_text_truncates_at_a_char_boundary() {
        let xml = "<title>ééééé</title>".as_bytes();
        let mut reader = XmlReader::new(xml);
        let mut buf = Vec::new();
        let limits = ParserLimits {
            max_text_length: 5,
            ..ParserLimits::default()
        };
        assert_matches!(reader.read_event_into(&mut buf), Event::Start(_));
        buf.clear();
        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "éé");
    }

    #[test]
    fn test_read_xhtml_content_truncates_over_the_limit() {
        let xml = "<content type=\"xhtml\"><div>éééééé</div></content>".as_bytes();
        let mut reader = XmlReader::new(xml);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let limits = ParserLimits {
            max_text_length: 5,
            ..ParserLimits::default()
        };
        assert_eq!(
            read_xhtml_content(&mut reader, &mut buf, &limits).value,
            "éé"
        );
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        assert!(feed.bozo);
    }

    #[test]
    fn test_read_text_numeric_char_ref() {
        let xml = b"<guid>https://example.com/?post_type=webcomic1&#038;p=3172</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "https://example.com/?post_type=webcomic1&p=3172");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_read_text_amp_entity() {
        let xml = b"<guid>https://example.com/?a=1&amp;b=2</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "https://example.com/?a=1&b=2");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_read_text_hex_char_ref() {
        let xml = b"<guid>https://example.com/?a=1&#x26;b=2</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "https://example.com/?a=1&b=2");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_read_text_multiple_entities() {
        let xml = b"<guid>https://example.com/?a=1&amp;b=2&amp;c=3</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "https://example.com/?a=1&b=2&c=3");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_read_text_unknown_entity_preserved() {
        // Unknown entities should be kept verbatim, not cause errors (bozo pattern).
        let xml = b"<guid>https://example.com/?a=1&customEntity;b=2</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "https://example.com/?a=1&customEntity;b=2");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_mixed_valid_and_unknown_entities() {
        // Mix of standard and unknown entities — all should resolve without error.
        let xml = b"<title>AT&amp;T&unknown;rocks</title>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "AT&T&unknown;rocks");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_malformed_hex_char_ref() {
        // &#x; (no hex digits after x) must be preserved verbatim, not cause an error.
        let xml = b"<guid>pre&#x;suf</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "pre&#x;suf");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_malformed_decimal_char_ref() {
        // &#; (no digits at all) must be preserved verbatim, not cause an error.
        let xml = b"<guid>pre&#;suf</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "pre&#;suf");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_empty_entity_name() {
        // &; (empty entity name) must be preserved verbatim, not cause an error.
        let xml = b"<guid>pre&;suf</guid>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "pre&;suf");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_xhtml_content_preserves_markup() {
        let xml = b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>Hello <b>world</b></p></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert_eq!(result, "<p>Hello <b>world</b></p>");
        assert!(!reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_no_outer_div() {
        let xml = b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>Hello <b>world</b></p></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert!(!result.contains("<div"), "outer <div> must be stripped");
        assert!(!reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_empty() {
        let xml =
            b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert_eq!(result, "");
        assert!(!reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_no_div_wrapper_no_panic() {
        // Malformed: no <div> wrapper at all — must return empty and signal bozo
        let xml = b"<content type=\"xhtml\"></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert_eq!(result, "");
        assert!(reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_truncated_before_the_wrapper_reports_it_missing() {
        let mut reader = XmlReader::new(b"<content type=\"xhtml\">");
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default());
        assert!(reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_xml_error_is_not_a_missing_wrapper() {
        let xml = b"<content type=\"xhtml\"><!-- unterminated";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert_eq!(result, "");
        assert!(!reader.missing_xhtml_div());
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        assert!(feed.bozo);
        assert!(
            feed.bozo_exception
                .unwrap()
                .starts_with("XML parsing error")
        );
    }

    #[test]
    fn test_read_xhtml_content_nested_elements() {
        let xml = b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><ul><li>A</li><li>B</li></ul></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert!(result.contains("<ul>"));
        assert!(result.contains("<li>A</li>"));
        assert!(result.contains("<li>B</li>"));
        assert!(!result.contains("<div"));
        assert!(!reader.missing_xhtml_div());
    }

    #[test]
    fn test_read_xhtml_content_preserves_entities() {
        // Bug #215: &amp; and &lt; must survive the round-trip through serialize_inner_xml
        let xml = b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>Tom &amp; Jerry &lt;rocks&gt;</p></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert!(!reader.missing_xhtml_div());
        assert!(
            result.contains("&amp;"),
            "& must be escaped as &amp; in output, got: {result}"
        );
        assert!(
            result.contains("&lt;"),
            "< must be escaped as &lt; in output, got: {result}"
        );
        assert!(
            !result.contains("Tom & Jerry"),
            "bare & must not appear in output, got: {result}"
        );
    }

    #[test]
    fn test_read_xhtml_content_apos_and_quot_decoded() {
        // #316: &apos; must become ' and &quot; must become " in xhtml output
        let xml = b"<content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>it&apos;s a &quot;test&quot;</p></div></content>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = read_xhtml_content(&mut reader, &mut buf, &ParserLimits::default()).value;
        assert!(!reader.missing_xhtml_div());
        assert!(
            result.contains("it's a"),
            "&apos; must decode to literal apostrophe, got: {result}"
        );
        assert!(
            result.contains("\"test\""),
            "&quot; must decode to literal quote, got: {result}"
        );
        assert!(
            !result.contains("&apos;"),
            "&apos; must not remain escaped in output, got: {result}"
        );
        assert!(
            !result.contains("&quot;"),
            "&quot; must not remain escaped in output, got: {result}"
        );
    }

    #[test]
    fn test_skip_element_basic() {
        let xml = b"<parent><child>content</child></parent>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();
        let depth = 1;

        // Skip to after the start tag
        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }
        buf.clear();

        let result = skip_element(&mut reader, &mut buf, &limits, depth);
        assert!(result.is_ok());
    }

    fn skip_after_first_start(xml: &[u8]) -> (Result<()>, XmlReader<'_>, Vec<u8>) {
        let mut reader = XmlReader::new(xml);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = skip_element(&mut reader, &mut buf, &ParserLimits::default(), 1);
        buf.clear();
        (result, reader, buf)
    }

    #[test]
    fn test_skip_element_leaves_the_following_sibling_next() {
        let (result, mut reader, mut buf) = skip_after_first_start(b"<a><b>t</b><c/></a><s/>");
        assert!(result.is_ok());
        match reader.read_event_into(&mut buf) {
            Event::Empty(e) => assert_eq!(e.name().as_ref(), "s"),
            other => panic!("expected <s/> next, got {other:?}"),
        }
    }

    #[test]
    fn test_skip_element_stops_at_end_of_input_inside_the_element() {
        let (result, mut reader, mut buf) = skip_after_first_start(b"<a><b>text");
        assert!(result.is_ok());
        assert_matches!(reader.read_event_into(&mut buf), Event::Eof);
    }

    #[test]
    fn test_skip_element_records_the_xml_error_inside_the_element() {
        let (result, reader, _) = skip_after_first_start(b"<a><b>x</b></");
        assert!(result.is_ok(), "{result:?}");
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        assert!(
            feed.bozo_exception
                .is_some_and(|e| e.starts_with("XML parsing error"))
        );
    }

    #[test]
    fn test_skip_element_rejects_nesting_beyond_the_limit() {
        let xml = b"<r><a><b><c></c></b></a></r>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let result = skip_element(&mut reader, &mut buf, &limits, 1);
        assert_matches!(result, Err(FeedError::InvalidFormat(_)));
    }

    #[test]
    fn test_parse_georss_where_returns_the_gml_point() {
        let xml = b"<where><gml:Point><gml:pos>45.256 -71.92</gml:pos></gml:Point></where>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let result = parse_georss_where(&mut reader, &mut buf, &ParserLimits::default(), 1);
        assert_eq!(
            result.ok(),
            Some((Some(GeoLocation::point(45.256, -71.92)), None))
        );
    }

    #[test]
    fn test_resolve_entity_valid_named() {
        let xml = b"<t>&amp;</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "&");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_resolve_entity_valid_numeric() {
        let xml = b"<t>&#38;</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "&");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn test_resolve_entity_unknown_named() {
        let xml = b"<t>&foo;</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "&foo;");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_returns_bozo_on_unknown_entity() {
        let xml = b"<t>hello &custom; world</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "hello &custom; world");
        assert!(reader.unresolved_entities() > 0);
    }

    #[test]
    fn test_read_text_no_bozo_on_standard_entities() {
        let xml = b"<t>a&amp;b&lt;c&gt;</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "a&b<c>");
        assert_eq!(reader.unresolved_entities(), 0);
    }

    #[test]
    fn entry_capacity_hint_follows_input_size_within_the_entry_limit() {
        let limits = ParserLimits::default().with_max_entries(100);
        assert_eq!(entry_capacity_hint(0, &limits), 0);
        assert_eq!(entry_capacity_hint(5 * 1024 + 7, &limits), 5);
        assert_eq!(entry_capacity_hint(usize::MAX, &limits), 100);
    }

    #[test]
    fn test_read_text_mixed_entities_bozo() {
        let xml = b"<t>&amp;&unknown;</t>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        let text = read_text(&mut reader, &mut buf, &ParserLimits::default());
        assert_eq!(text, "&&unknown;");
        assert!(reader.unresolved_entities() > 0);
    }

    fn parse_namespaces_from_element(xml: &[u8], limits: &ParserLimits) -> ParsedFeed {
        let mut reader = XmlReader::new(xml);
        let mut buf = Vec::new();
        let mut feed = init_feed(crate::types::FeedVersion::Rss20);
        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(e) | Event::Empty(e) => {
                    extract_namespaces(&e, &mut feed, limits);
                    break;
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        feed
    }

    #[test]
    fn test_extract_namespaces_default_and_prefixed() {
        let xml = b"<rss xmlns=\"http://default.example.com/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"/>";
        let limits = ParserLimits::default();
        let feed = parse_namespaces_from_element(xml, &limits);
        assert!(!feed.bozo);
        assert_eq!(
            feed.namespaces.get("").map(String::as_str),
            Some("http://default.example.com/")
        );
        assert_eq!(
            feed.namespaces.get("dc").map(String::as_str),
            Some("http://purl.org/dc/elements/1.1/")
        );
    }

    #[test]
    fn test_extract_namespaces_empty_default() {
        let xml = b"<rss xmlns=\"\"/>";
        let limits = ParserLimits::default();
        let feed = parse_namespaces_from_element(xml, &limits);
        assert!(!feed.bozo);
        assert_eq!(feed.namespaces.get("").map(String::as_str), Some(""));
    }

    #[test]
    fn test_extract_namespaces_no_xmlns() {
        let xml = b"<rss version=\"2.0\"/>";
        let limits = ParserLimits::default();
        let feed = parse_namespaces_from_element(xml, &limits);
        assert!(!feed.bozo);
        assert!(feed.namespaces.is_empty());
    }

    #[test]
    fn test_extract_namespaces_limit_exceeded_sets_bozo() {
        let xml =
            b"<rss xmlns:a=\"http://a.com/\" xmlns:b=\"http://b.com/\" xmlns:c=\"http://c.com/\"/>";
        let limits = ParserLimits {
            max_namespaces: 2,
            ..ParserLimits::default()
        };
        let feed = parse_namespaces_from_element(xml, &limits);
        assert!(feed.bozo);
        assert_eq!(feed.namespaces.len(), 2);
    }

    #[test]
    fn test_extract_namespaces_uri_too_long_sets_bozo() {
        let long_uri = "http://".to_string() + &"a".repeat(200);
        let xml = format!("<rss xmlns:dc=\"{long_uri}\"/>");
        let limits = ParserLimits {
            max_attribute_length: 100,
            ..ParserLimits::default()
        };
        let feed = parse_namespaces_from_element(xml.as_bytes(), &limits);
        assert!(feed.bozo);
        assert!(feed.namespaces.is_empty());
    }

    #[test]
    fn test_read_text_strips_null_bytes() {
        let xml = b"<title>Hello\x00World</title>";
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let limits = ParserLimits::default();

        loop {
            match reader.read_event_into(&mut buf) {
                Event::Start(_) => break,
                Event::Eof => panic!("Unexpected EOF"),
                _ => {}
            }
            buf.clear();
        }

        let text = read_text(&mut reader, &mut buf, &limits);
        assert_eq!(text, "HelloWorld");
    }

    fn admit_probe(xml: &[u8], limits: &ParserLimits) -> Result<bool> {
        let mut reader = XmlReader::new(xml);
        let mut buf = Vec::new();
        advance_past_start(&mut reader, &mut buf);
        advance_past_start(&mut reader, &mut buf);
        let mut feed = ParsedFeed::new();
        admit_or_skip_entry(&mut feed, &mut reader, &mut buf, limits, 3)
    }

    #[test]
    fn test_admit_or_skip_entry_skips_the_over_limit_entry() {
        let limits = ParserLimits::default().with_max_entries(0);
        let admitted = admit_probe(b"<f><entry><a/></entry><s/></f>", &limits);
        assert_matches!(admitted, Ok(false));
    }

    #[test]
    fn test_admit_or_skip_entry_reports_nesting_error_inside_over_limit_entry() {
        let limits = ParserLimits::default()
            .with_max_entries(0)
            .with_max_nesting_depth(3);
        let admitted = admit_probe(b"<f><entry><a><b/></a></entry></f>", &limits);
        assert!(admitted.is_err(), "{admitted:?}");
    }
}
