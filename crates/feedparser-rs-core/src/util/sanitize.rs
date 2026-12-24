//! HTML sanitization utilities
//!
//! This module provides functions for sanitizing HTML content to prevent XSS attacks
//! while preserving safe formatting.

use super::base_url::BaseUrlContext;
use super::html_cost::{UrlBudget, within_serializer_budget};
use super::tag_bounds::within_tag_bounds;
use super::{foreign_names, inner_base};
use crate::ParserLimits;
use crate::types::{
    Content, Entry, EntryField, FeedField, FeedMeta, MimeType, ParsedFeed, TextConstruct, TextType,
    TypeOrigin,
};
use ammonia::{Builder, UrlRelative, UrlRelativeEvaluate};
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Tags `sanitize_html` keeps; every other tag is stripped (its children are
/// kept, unwrapped).
const SAFE_TAGS: &[&str] = &[
    // Text formatting
    "a",
    "abbr",
    "acronym",
    "b",
    "cite",
    "code",
    "em",
    "i",
    "kbd",
    "mark",
    "s",
    "samp",
    "small",
    "strike",
    "strong",
    "sub",
    "sup",
    "u",
    "var", // Structural
    "br",
    "div",
    "hr",
    "p",
    "span", // Headings
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6", // Lists
    "dd",
    "dl",
    "dt",
    "li",
    "ol",
    "ul", // Tables
    "caption",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr", // Quotes
    "blockquote",
    "q",   // Pre-formatted
    "pre", // Media
    "img",
];

/// `rel` that sanitizing sets on every link.
pub(super) const LINK_REL: &str = "nofollow noopener noreferrer";

/// The tags a sanitizer keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeptTags {
    /// [`SAFE_TAGS`].
    Safe,
    /// Also the [`UNWRAPPED_BLOCKS`].
    SafeAndBlocks,
}

impl KeptTags {
    fn builder(self) -> &'static Builder<'static> {
        match self {
            Self::Safe => &SAFE_HTML_BUILDER,
            Self::SafeAndBlocks => &BLOCK_KEEPING_BUILDER,
        }
    }
}

/// Shared, built-once sanitizer configuration.
///
/// Built lazily on first use (ammonia uses this same `LazyLock<Builder<'static>>`
/// pattern internally for its own default cleaner). Rebuilding the tag/attribute
/// `HashSet`s and `Builder` on every call was measured to cost ~12x on a typical
/// feed once `sanitize_feed` started calling this function dozens of times per
/// entry instead of zero (#438) — building it once amortizes that cost to nothing.
static SAFE_HTML_BUILDER: LazyLock<Builder<'static>> =
    LazyLock::new(|| safe_html_builder(KeptTags::Safe));

static BLOCK_KEEPING_BUILDER: LazyLock<Builder<'static>> =
    LazyLock::new(|| safe_html_builder(KeptTags::SafeAndBlocks));

fn safe_html_builder(kept: KeptTags) -> Builder<'static> {
    let mut safe_tags: HashSet<&'static str> = SAFE_TAGS.iter().copied().collect();
    if kept == KeptTags::SafeAndBlocks {
        safe_tags.extend(UNWRAPPED_BLOCKS);
    }

    let safe_attrs: HashSet<&'static str> = ["alt", "cite", "class", "href", "id", "src", "title"]
        .into_iter()
        .collect();

    let safe_url_schemes: HashSet<&'static str> = ["http", "https", "mailto"].into_iter().collect();

    let mut builder = Builder::default();
    builder
        .tags(safe_tags)
        .generic_attributes(safe_attrs)
        .link_rel(Some(LINK_REL))
        .url_schemes(safe_url_schemes);
    builder
}

/// Configuration of [`strip_tags`]: no tag survives.
static TEXT_ONLY_BUILDER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::default();
    builder.tags(HashSet::new());
    builder
});

/// Sanitize HTML content, removing dangerous tags and attributes
///
/// This function uses ammonia to clean HTML content, allowing only safe tags
/// and attributes. It's designed to match feedparser's sanitization behavior.
///
/// Input that is nested deeper than [`ParserLimits::max_html_nesting_depth`], that holds a tag
/// with more than 1024 attributes or more than 16 `<html>` start tags, that leaves too many
/// formatting elements, attributes on them or long attribute names open, or whose sanitized
/// form would not stay proportional to it in size and time is not parsed as markup: it is
/// returned as escaped text, with its character references decoded once.
///
/// # Arguments
///
/// * `input` - HTML string to sanitize
///
/// # Returns
///
/// Sanitized HTML string with dangerous content removed
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::sanitize::sanitize_html;
///
/// let unsafe_html = r#"<p>Hello</p><script>alert('XSS')</script>"#;
/// let safe_html = sanitize_html(unsafe_html);
/// assert_eq!(safe_html, "<p>Hello</p>");
/// ```
pub fn sanitize_html(input: &str) -> String {
    sanitize_html_bounded(input, ParserLimits::default().max_html_nesting_depth)
}

/// Decode HTML entities to Unicode characters
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::sanitize::decode_entities;
///
/// assert_eq!(decode_entities("&lt;p&gt;Hello&lt;/p&gt;"), "<p>Hello</p>");
/// assert_eq!(decode_entities("&amp;amp;"), "&amp;");
/// ```
pub fn decode_entities(input: &str) -> String {
    html_escape::decode_html_entities(input).to_string()
}

/// Strip all HTML tags, leaving only text content
///
/// Input rejected for the reasons given in [`sanitize_html`] is escaped instead, so the
/// result never contains a tag.
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::sanitize::strip_tags;
///
/// assert_eq!(strip_tags("<p>Hello <b>world</b></p>"), "Hello world");
/// ```
pub fn strip_tags(input: &str) -> String {
    clean_bounded(
        &TEXT_ONLY_BUILDER,
        input,
        ParserLimits::default().max_html_nesting_depth,
    )
}

/// Elements that switch the tokenizer out of the data state or enter SVG/MathML, so their
/// opener is markup whether or not it is closed.
pub(super) const ACTIVE_ELEMENTS: &[&str] = &[
    "frameset",
    "iframe",
    "math",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "script",
    "style",
    "svg",
    "template",
    "textarea",
    "title",
    "xmp",
];

/// Elements whose attributes embed, submit, rebase or load: left unclosed, one takes the
/// attributes of the consumer's next tag. `a` and `img` only repeat a link or image the
/// consumer already renders, so they are not listed.
const ABSORBING_ELEMENTS: &[&str] = &[
    "applet", "audio", "base", "button", "embed", "form", "frame", "input", "isindex", "link",
    "meta", "object", "portal", "source", "track", "video",
];

/// Line and section breaks that feeds write without a closing tag; their opener is markup.
const BREAK_ELEMENTS: &[&str] = &["br", "hr", "wbr"];

/// How much a value of undeclared type reads like markup, in increasing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MarkupSignal {
    /// Plain text, left as it is.
    Plain,
    /// Prose that only looks like markup, such as `if x<y` or `Vec<Title>`: escaped, so that
    /// nothing is lost (#739).
    Lookalike,
    /// Markup or a character reference: sanitized.
    Markup,
}

/// What `value` holds, which tells markup apart from plain text in formats that do not
/// declare a type (#694, #716).
///
/// A [`MarkupSignal::Plain`] value is left unsanitized. It is not HTML-inert, so consumers
/// still have to escape it, but inserted unescaped into element content it cannot supply an
/// attribute value, switch the tokenizer state, hold an unclosed opener of an
/// [`ABSORBING_ELEMENTS`] element, or emit an end tag, comment or doctype reaching past
/// itself. It can leave elements open: a closed `<form>` or `<table>` without attributes is
/// plain, as in Python feedparser. O(n), no allocation.
pub(crate) fn markup_signal(value: &str) -> MarkupSignal {
    let bytes = value.as_bytes();
    let mut scanner = MarkupScanner::new(bytes);
    let mut signal = MarkupSignal::Plain;
    for (at, found) in value.match_indices(['<', '&']) {
        if found == "<" {
            signal = signal.max(scanner.opener(at + 1));
        } else if starts_reference(&bytes[at + 1..]) {
            signal = MarkupSignal::Markup;
        }
        if signal == MarkupSignal::Markup {
            break;
        }
    }
    signal
}

/// Position of the next byte of one class. Queries must not go backwards, which keeps all
/// of them together linear.
struct Cursor {
    matches: fn(u8) -> bool,
    found: Option<usize>,
}

impl Cursor {
    const fn new(matches: fn(u8) -> bool) -> Self {
        Self {
            matches,
            found: None,
        }
    }

    /// Index of the first matching byte at or after `from`, or `bytes.len()`.
    fn seek(&mut self, bytes: &[u8], from: usize) -> usize {
        if let Some(found) = self.found.filter(|&found| found >= from) {
            return found;
        }
        let found = bytes
            .iter()
            .skip(from)
            .position(|&b| (self.matches)(b))
            .map_or(bytes.len(), |offset| from + offset);
        self.found = Some(found);
        found
    }
}

struct MarkupScanner<'a> {
    bytes: &'a [u8],
    close: Cursor,
    equals: Cursor,
    hyphen: Cursor,
    at_sign: Cursor,
    name_end: Cursor,
}

impl<'a> MarkupScanner<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            close: Cursor::new(|b| b == b'>'),
            equals: Cursor::new(|b| b == b'='),
            hyphen: Cursor::new(|b| b == b'-'),
            at_sign: Cursor::new(|b| b == b'@'),
            name_end: Cursor::new(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>')),
        }
    }

    fn unclosed(&mut self, from: usize) -> bool {
        self.close.seek(self.bytes, from) == self.bytes.len()
    }

    /// What the `<` just before `start` opens.
    fn opener(&mut self, start: usize) -> MarkupSignal {
        match self.bytes.get(start..).unwrap_or_default() {
            [b'!', ..] => MarkupSignal::Markup,
            [b'/', b'>', ..] => MarkupSignal::Plain,
            [b'/', first, ..] if first.is_ascii_alphabetic() => MarkupSignal::Markup,
            // A closed bogus comment only holds text of the value itself.
            [b'?' | b'/', ..] if self.unclosed(start) => MarkupSignal::Lookalike,
            [first, ..] if first.is_ascii_alphabetic() => self.start_tag(start),
            _ => MarkupSignal::Plain,
        }
    }

    fn start_tag(&mut self, start: usize) -> MarkupSignal {
        let close = self.close.seek(self.bytes, start);
        let closed = close < self.bytes.len();
        let name_end = self.name_end.seek(self.bytes, start);
        let name = &self.bytes[start..name_end];
        if self.equals.seek(self.bytes, start) < close {
            // A value cut inside a real tag is truncated HTML, so an unclosed one has to name
            // an element. The name is checked first: without a `<` in it, the attribute scan
            // behind it runs for one opener only, which keeps the whole scan linear.
            let is_tag_name = if closed {
                !name.contains(&b'<')
            } else {
                is_element(name)
            };
            return if is_tag_name && names_attribute(&self.bytes[name_end..]) {
                MarkupSignal::Markup
            } else {
                MarkupSignal::Lookalike
            };
        }
        // `<jane@my-company.com>` is an address, not a custom element.
        let custom_element = closed
            && self.hyphen.seek(self.bytes, start) < name_end
            && self.at_sign.seek(self.bytes, start) >= name_end;
        // Only lowercase `p`: `Pin<P>` is a generic.
        if closed && (name == b"p" || contains_name_ci(BREAK_ELEMENTS, name)) {
            MarkupSignal::Markup
        } else if custom_element
            || contains_name_ci(ACTIVE_ELEMENTS, name)
            || (!closed && contains_name_ci(ABSORBING_ELEMENTS, name))
        {
            MarkupSignal::Lookalike
        } else {
            MarkupSignal::Plain
        }
    }
}

/// Whether `name` is an element that sanitizing keeps or has to remove.
fn is_element(name: &[u8]) -> bool {
    [SAFE_TAGS, ACTIVE_ELEMENTS, ABSORBING_ELEMENTS]
        .iter()
        .any(|names| contains_name_ci(names, name))
}

/// Whether `rest`, the bytes after an element name, goes on with attributes up to an `=`.
///
/// Prose such as `<b and c = d` reads the same after a valueless attribute or a spaced `=`,
/// so the value then has to be quoted.
fn names_attribute(mut rest: &[u8]) -> bool {
    let mut valueless = false;
    loop {
        let separators = rest
            .iter()
            .take_while(|b| b.is_ascii_whitespace() || **b == b'/')
            .count();
        rest = &rest[separators..];
        let len = rest
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b':' | b'_'))
            .count();
        if len == 0 {
            return false;
        }
        let after = &rest[len..];
        if !valueless && after.first() == Some(&b'=') {
            return true;
        }
        rest = after.trim_ascii_start();
        if let Some(value) = rest.strip_prefix(b"=") {
            return matches!(value.trim_ascii_start(), [b'"' | b'\'', ..]);
        }
        valueless = true;
    }
}

/// Whether `rest`, the bytes after a `&`, completes `name;`, `#d;` or `#xh;`.
fn starts_reference(rest: &[u8]) -> bool {
    let (body, is_member): (&[u8], fn(&u8) -> bool) = match rest {
        [b'#', b'x' | b'X', tail @ ..] => (tail, u8::is_ascii_hexdigit),
        [b'#', tail @ ..] => (tail, u8::is_ascii_digit),
        [first, ..] if first.is_ascii_alphabetic() => (rest, u8::is_ascii_alphanumeric),
        _ => return false,
    };
    let len = body.iter().take_while(|b| is_member(b)).count();
    len > 0 && body.get(len) == Some(&b';')
}

/// Sanitize every HTML-bearing field of a parsed feed, in place.
///
/// This is the single enforcement point for `ParseOptions::sanitize_html`. Format
/// parsers populate ~85 fields across `FeedMeta` and `Entry` that can carry markup;
/// sanitizing only at the handful of `set_*` convenience helpers would miss most of
/// them (all of RSS 1.0, every `entry.content` push, `dc:*`/`media:*` fields). Walking
/// the fully parsed structure once, after all format-specific parsing has finished,
/// is the only way to cover every call site without duplicating sanitization logic
/// into each parser.
///
/// Where the parser guessed the type because the element declares none, text that only looks
/// like markup (`Vec<Title>`) is escaped instead of stripped. Relative URLs inside HTML are left as written; only parsing
/// resolves them ([`crate::ParseOptions::resolve_relative_uris`]).
///
/// Fields are matched against Python feedparser's `can_contain_dangerous_markup` set:
/// `Tag.term`/`label`, `Person.name`, `Enclosure.title`, `comments`,
/// `slash_hit_parade`, `Generator.name`, and podcast free-text fields are
/// deliberately excluded, since they are not rendered as markup by consumers.
///
/// # Examples
///
/// ```
/// use feedparser_rs::{ParserLimits, parse, util::sanitize::sanitize_feed};
///
/// let xml = br#"<rss version="2.0"><channel><title>Feed</title>
///     <item><title>Post</title>
///     <description>&lt;script&gt;alert(1)&lt;/script&gt;Hi</description></item>
/// </channel></rss>"#;
/// let mut feed = parse(xml).unwrap();
/// sanitize_feed(&mut feed, &ParserLimits::default());
/// assert!(!feed.entries[0].summary.as_deref().unwrap_or("").contains("<script>"));
/// ```
pub fn sanitize_feed(feed: &mut ParsedFeed, limits: &ParserLimits) {
    sanitize_parsed_feed(feed, limits, UrlResolution::Keep);
}

/// Block elements that [`sanitize_feed`] unwraps and [`sanitize_feed_keeping_blocks`] keeps.
///
/// The names are lowercase. A consumer that turns HTML into text reads each as a word
/// boundary.
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::sanitize::{UNWRAPPED_BLOCKS, sanitize_html};
///
/// assert!(UNWRAPPED_BLOCKS.contains(&"section"));
/// assert_eq!(sanitize_html("<section>a</section>"), "a");
/// ```
pub const UNWRAPPED_BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "center",
    "details",
    "dialog",
    "dir",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "header",
    "hgroup",
    "legend",
    "main",
    "menu",
    "nav",
    "search",
    "section",
    "summary",
];

/// [`sanitize_feed`] that keeps the [`UNWRAPPED_BLOCKS`], for text extraction.
///
/// Sanitizing unwraps those elements and loses the word boundaries they make. This function
/// treats the same fields with the same bounds, escaping and plain-text exemptions, keeps only
/// the allow-listed attributes on the blocks too, and leaves relative URLs as written. For a
/// value within the bounds, removing the block tags from its result gives what
/// [`sanitize_feed`] gives. Use [`sanitize_feed`] for rendering.
///
/// The feed must have been parsed with
/// [`ParseOptions::sanitize_html`](crate::ParseOptions::sanitize_html) off: sanitizing has
/// already removed the block tags otherwise.
///
/// # Examples
///
/// ```
/// use feedparser_rs::{
///     ParseOptions, ParserLimits, parse_with_options,
///     util::sanitize::sanitize_feed_keeping_blocks,
/// };
///
/// let xml = br#"<rss version="2.0"><channel><title>Feed</title>
///     <item><description><![CDATA[<section onclick="x()">a</section>]]></description></item>
/// </channel></rss>"#;
/// let options = ParseOptions::default().with_sanitize_html(false);
/// let mut feed = parse_with_options(xml, &options).unwrap();
/// sanitize_feed_keeping_blocks(&mut feed, &ParserLimits::default());
/// assert_eq!(feed.entries[0].summary.as_deref(), Some("<section>a</section>"));
/// ```
pub fn sanitize_feed_keeping_blocks(feed: &mut ParsedFeed, limits: &ParserLimits) {
    Sanitizer::new(limits, UrlResolution::Keep, KeptTags::SafeAndBlocks).run(feed);
}

/// [`sanitize_feed`] as parsing runs it, with a say on relative URLs inside HTML.
pub(crate) fn sanitize_parsed_feed(
    feed: &mut ParsedFeed,
    limits: &ParserLimits,
    urls: UrlResolution,
) {
    Sanitizer::new(limits, urls, KeptTags::Safe).run(feed);
}

/// Whether relative URLs inside HTML are joined to the base of the value holding them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UrlResolution {
    /// Join them.
    Resolve,
    /// Leave them as written.
    Keep,
}

/// Resolves the relative URLs of one value while ammonia cleans it.
struct EmbeddedUrls {
    base: BaseUrlContext,
    budget: UrlBudget,
}

impl UrlRelativeEvaluate<'_> for EmbeddedUrls {
    fn evaluate<'url>(&self, url: &'url str) -> Option<Cow<'url, str>> {
        let resolved = resolve_embedded(&self.base, &self.budget, url);
        Some(resolved.map_or(Cow::Borrowed(url), Cow::Owned))
    }
}

/// `url`, found inside a value, joined to `base`. `None` keeps it as written: a fragment, a URL
/// that is not relative or does not join to a web one, or one `budget` no longer covers.
pub(super) fn resolve_embedded(
    base: &BaseUrlContext,
    budget: &UrlBudget,
    url: &str,
) -> Option<String> {
    // A fragment points into the value itself, and joining it would copy the base's query,
    // possibly a private token, into the HTML.
    let fragment = url.trim_start_matches(|c| c <= ' ').starts_with('#');
    if fragment || budget.is_spent() {
        return None;
    }
    // Ammonia filters schemes, so a resolved URL must be a web one.
    base.resolve_reference(url).filter(|resolved| {
        (resolved.starts_with("http:") || resolved.starts_with("https:")) && budget.admits(resolved)
    })
}

/// Whether the `xml:base` attributes of a value's elements apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InnerBases {
    /// The value is declared to be HTML, where `xml:base` means nothing.
    Ignored,
    /// The value is XHTML, or its type is not declared and such an attribute shows that it
    /// was written as XHTML.
    Applied,
}

/// The sanitizer of one feed.
struct Sanitizer {
    max_depth: usize,
    urls: UrlResolution,
    kept: KeptTags,
    /// Built on the first value with a base; only its URL evaluator changes afterwards.
    resolving: Option<Builder<'static>>,
}

impl Sanitizer {
    const fn new(limits: &ParserLimits, urls: UrlResolution, kept: KeptTags) -> Self {
        Self {
            max_depth: limits.max_html_nesting_depth,
            urls,
            kept,
            resolving: None,
        }
    }

    fn run(&mut self, feed: &mut ParsedFeed) {
        self.feed_meta(&mut feed.feed);
        for entry in &mut feed.entries {
            self.entry(entry);
        }
    }

    fn clean(&mut self, inner: InnerBases, input: &str, base: Option<&str>) -> String {
        // A URL attribute needs a `=`.
        let resolves = self.urls == UrlResolution::Resolve && input.contains('=');
        let base = base.filter(|_| resolves);
        // An absolute inner base resolves links without a base of the value.
        let inner_bases = resolves && inner == InnerBases::Applied && input.contains("xml:base");
        if base.is_none() && !inner_bases {
            return clean_bounded(self.kept.builder(), input, self.max_depth);
        }
        let Some(markup) = parsable(input, self.max_depth) else {
            return escape_unparsed(input);
        };
        let (markup, budget) = if inner_bases {
            apply_inner_bases(&markup, input, base, self.max_depth)
        } else {
            (Cow::Borrowed(markup.as_ref()), UrlBudget::new(input))
        };
        let Some(base) = base else {
            return self.kept.builder().clean(&markup).to_string();
        };
        let kept = self.kept;
        let builder = self
            .resolving
            .get_or_insert_with(|| safe_html_builder(kept));
        builder.url_relative(UrlRelative::Custom(Box::new(EmbeddedUrls {
            base: BaseUrlContext::with_base(base),
            budget,
        })));
        builder.clean(&markup).to_string()
    }

    /// Sanitize the HTML-bearing fields of `FeedMeta`.
    fn feed_meta(&mut self, meta: &mut FeedMeta) {
        self.pair(&mut meta.title, &mut meta.title_detail);
        self.pair(&mut meta.subtitle, &mut meta.subtitle_detail);
        self.pair(&mut meta.summary, &mut meta.summary_detail);
        self.pair(&mut meta.rights, &mut meta.rights_detail);
        let bases = &meta.bases;
        self.if_markup(&mut meta.dc_rights, bases.get(&FeedField::DcRights));

        if let Some(image) = &mut meta.image {
            self.if_markup(&mut image.title, bases.get(&FeedField::ImageTitle));
            let base = bases.get(&FeedField::ImageDescription);
            self.if_markup(&mut image.description, base);
        }
        if let Some(textinput) = &mut meta.textinput {
            self.if_markup(&mut textinput.title, bases.get(&FeedField::TextInputTitle));
            let base = bases.get(&FeedField::TextInputDescription);
            self.if_markup(&mut textinput.description, base);
        }
        if let Some(itunes) = &mut meta.itunes {
            self.if_markup(&mut itunes.subtitle, bases.get(&FeedField::ItunesSubtitle));
            self.if_markup(&mut itunes.summary, bases.get(&FeedField::ItunesSummary));
        }
    }

    /// Sanitize the HTML-bearing fields of `Entry`.
    fn entry(&mut self, entry: &mut Entry) {
        self.pair(&mut entry.title, &mut entry.title_detail);
        self.pair(&mut entry.subtitle, &mut entry.subtitle_detail);
        self.pair(&mut entry.summary, &mut entry.summary_detail);
        self.pair(&mut entry.rights, &mut entry.rights_detail);
        let bases = &entry.bases;
        self.if_markup(&mut entry.dc_rights, bases.get(&EntryField::DcRights));
        self.if_markup(&mut entry.media_title, bases.get(&EntryField::MediaTitle));
        let base = bases.get(&EntryField::MediaDescription);
        self.if_markup(&mut entry.media_description, base);

        for content in &mut entry.content {
            self.content(content);
        }

        if let Some(source) = &mut entry.source {
            let fallback = source.base.as_deref();
            // A source value has lost its declared type, which may have been `html`.
            let base = bases.own(&EntryField::SourceTitle).or(fallback);
            self.if_markup_as(InnerBases::Ignored, &mut source.title, base);
            let base = bases.own(&EntryField::SourceRights).or(fallback);
            self.if_markup_as(InnerBases::Ignored, &mut source.rights, base);
        }
        if let Some(itunes) = &mut entry.itunes {
            self.if_markup(&mut itunes.title, bases.get(&EntryField::ItunesTitle));
            self.if_markup(&mut itunes.subtitle, bases.get(&EntryField::ItunesSubtitle));
            self.if_markup(&mut itunes.summary, bases.get(&EntryField::ItunesSummary));
        }
    }

    /// Sanitize a flat/detail field pair, fail-closed on the detail's declared type.
    ///
    /// Only a `TextType::Text` detail skips sanitization, and the flat value skips it only
    /// while it equals that detail: another source may have filled it. A missing detail
    /// (`None`) is treated the same as `Html`/`Xhtml`: the parser could not establish
    /// that the value is safe plain text, so it must not be trusted by default.
    fn pair(&mut self, value: &mut Option<String>, detail: &mut Option<TextConstruct>) {
        let mirrors_detail = value.as_deref() == detail.as_ref().map(|d| d.value.as_str());
        if let Some(detail) = detail {
            if detail.content_type != TextType::Text {
                detail.value = self.detail_value(detail);
                // The flat value usually repeats the detail: parse it once.
                if mirrors_detail {
                    if let Some(value) = value {
                        value.clone_from(&detail.value);
                    }
                    return;
                }
            } else if mirrors_detail {
                return;
            }
        }
        let base = detail
            .as_ref()
            .filter(|_| mirrors_detail)
            .and_then(|d| d.base.as_deref());
        if let Some(value) = value {
            *value = self.clean(InnerBases::Ignored, value, base);
        }
    }

    /// The sanitized value of a detail that is not plain text.
    fn detail_value(&mut self, detail: &TextConstruct) -> String {
        if detail.origin == TypeOrigin::Guessed
            && detail.content_type == TextType::Html
            && markup_signal(&detail.value) == MarkupSignal::Lookalike
        {
            return html_escape::encode_text(&detail.value).into_owned();
        }
        let undeclared = detail.origin == TypeOrigin::Guessed;
        let inner = if undeclared || detail.content_type == TextType::Xhtml {
            InnerBases::Applied
        } else {
            InnerBases::Ignored
        };
        self.clean(inner, &detail.value, detail.base.as_deref())
    }

    /// Sanitize a `Content` block, fail-closed on its declared MIME type.
    ///
    /// Only an explicit `text/plain` type skips sanitization; a missing or
    /// unrecognized type (including `text/html`, `application/xhtml+xml`, and
    /// anything else) is sanitized.
    fn content(&mut self, content: &mut Content) {
        if content
            .content_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case(MimeType::TEXT_PLAIN))
        {
            return;
        }
        let inner = match content.content_type.as_deref() {
            Some(t) if t.eq_ignore_ascii_case("application/xhtml+xml") => InnerBases::Applied,
            _ => InnerBases::Ignored,
        };
        content.value = self.clean(inner, &content.value, content.base.as_deref());
    }

    /// Treats a field that has no type metadata, which is plain text unless it shows markup.
    fn if_markup(&mut self, value: &mut Option<String>, base: Option<&str>) {
        self.if_markup_as(InnerBases::Applied, value, base);
    }

    fn if_markup_as(&mut self, inner: InnerBases, value: &mut Option<String>, base: Option<&str>) {
        let Some(value) = value else {
            return;
        };
        match markup_signal(value) {
            MarkupSignal::Markup => *value = self.clean(inner, value, base),
            MarkupSignal::Lookalike => *value = html_escape::encode_text(value).into_owned(),
            MarkupSignal::Plain => {}
        }
    }
}

/// Sanitize HTML, falling back to plain-text escaping when the input is nested
/// deeper than `max_depth`, past the tag bounds or too costly to serialize.
///
/// Ammonia's HTML5 tree builder exhibits quadratic-time behavior on
/// pathologically deep tag nesting within a single text field (verified:
/// hundreds-of-times slowdown on a single deeply nested `<div>` chain). Rather
/// than feed such input to ammonia unbounded, it is instead escaped as plain
/// text via `escape_html_plain`, which is O(n) regardless of nesting shape and
/// still guarantees no markup survives (#438). The serialization cost is bounded the
/// same way (#684); the nesting check runs first because the cost check parses.
fn sanitize_html_bounded(input: &str, max_depth: usize) -> String {
    clean_bounded(&SAFE_HTML_BUILDER, input, max_depth)
}

fn clean_bounded(builder: &Builder<'_>, input: &str, max_depth: usize) -> String {
    parsable(input, max_depth).map_or_else(
        || escape_unparsed(input),
        |markup| builder.clean(&markup).to_string(),
    )
}

/// `input` as ammonia is to parse it, or `None` if parsing it would cost too much.
fn parsable(input: &str, max_depth: usize) -> Option<Cow<'_, str>> {
    let markup = foreign_names::rename(input);
    within_bounds(&markup, input, max_depth).then_some(markup)
}

/// Whether parsing `markup`, made from `input`, stays within the bounds that `input` allows.
fn within_bounds(markup: &str, input: &str, max_depth: usize) -> bool {
    !html_nesting_exceeds(markup, max_depth)
        && within_tag_bounds(markup)
        && within_serializer_budget(markup, input)
}

/// `markup`, made from `input`, with the links under its inner bases resolved, and what is left
/// of the URL budget. It stays as it is if the rewritten one is out of bounds: the tree builder
/// copies a formatting element, long URL included, into later blocks, and a rewritten value can
/// move where it ends a `CDATA` section in `svg`, making markup of text.
fn apply_inner_bases<'a>(
    markup: &'a str,
    input: &str,
    base: Option<&str>,
    max_depth: usize,
) -> (Cow<'a, str>, UrlBudget) {
    let budget = UrlBudget::new(input);
    match inner_base::resolve(markup, base, &budget) {
        Cow::Owned(resolved) if !within_bounds(&resolved, input, max_depth) => {
            (Cow::Borrowed(markup), UrlBudget::new(input))
        }
        resolved => (resolved, budget),
    }
}

/// A value that is not parsed, as text.
fn escape_unparsed(input: &str) -> String {
    escape_html_plain(&decode_entities(input))
}

/// HTML void elements — self-closing by the HTML5 spec, never nest. A gallery
/// of hundreds of `<img>`/`<br>` tags is not "deeply nested" and must not
/// trip the depth bound.
pub(super) const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Elements HTML5 implicitly closes when another instance of the same tag
/// opens without an explicit end tag (e.g. `<li>a<li>b` auto-closes the first
/// `<li>`). A long run of unclosed instances — common in real feed content
/// (list items, table rows/cells) — must not accumulate depth.
const AUTO_CLOSE_ELEMENTS: &[&str] = &["li", "option", "p", "td", "th", "tr"];

/// Elements that act as a scope barrier per HTML5's "has an element in
/// scope" algorithm: a closing tag cannot pop through one of these to reach
/// a same-named ancestor further down the stack. `</div>` while a `<table>`
/// is still open inside it does not close the div — the table blocks the
/// search, exactly as html5ever's tree builder behaves, so both elements
/// stay genuinely open (and genuinely nested) until the table itself closes.
const SCOPE_BARRIERS: &[&str] = &[
    "table", "td", "th", "caption", "object", "marquee", "applet",
];

/// HTML5's "formatting elements" (the list used by the tree builder's
/// adoption-agency/reconstruction algorithm). Repeating one of these unclosed
/// does not create the pathologically deep, expensive-to-sanitize DOM that
/// repeating a structural element (`<div>`, `<table>`, `<section>`, ...)
/// does — verified empirically during review: `<b>`/`<font>` repeated 40,000
/// times unclosed sanitize in ~200ms (linear), while `<div>`/`<section>` at
/// the same scale take 30+ seconds (quadratic). Excluded from the depth
/// count for the same reason void elements are: they are not the hazard this
/// guard exists to catch (#438). The pre-flight in `html_cost` holds them to limits of its own.
pub(super) const FORMATTING_ELEMENTS: &[&str] = &[
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u",
];

/// A field containing more than this many tags is treated as pathologically
/// nested regardless of what the depth stack reports. This is a cheap,
/// purely additive O(1) backstop, independent of how closely the tag-name
/// model above tracks html5ever's real semantics: legitimate feed content
/// never needs anywhere close to 10,000 tags in a single field, so bounding
/// total tag count here closes the whole class of "the depth heuristic
/// diverges from html5ever in some as-yet-undiscovered way" bugs, not just
/// the specific ones found so far (#438).
const MAX_TAGS_PER_FIELD: usize = 10_000;

/// Extract a tag's element name: the leading run of bytes up to the first
/// ASCII whitespace or `/` (attributes, or the trailing `/` of `<br/>`).
fn tag_name(inner: &[u8]) -> &[u8] {
    let end = inner
        .iter()
        .position(|b| b.is_ascii_whitespace() || *b == b'/')
        .unwrap_or(inner.len());
    &inner[..end]
}

pub(super) fn contains_name_ci(names: &[&str], name: &[u8]) -> bool {
    names
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n.as_bytes()))
}

/// Search the stack from the top for an element named `name`, stopping (and
/// reporting no match) if a [`SCOPE_BARRIERS`] element is encountered first
/// — mirrors html5ever's "has an element in scope" check.
fn find_in_scope(stack: &[&[u8]], name: &[u8]) -> Option<usize> {
    for (idx, tag) in stack.iter().enumerate().rev() {
        if tag.eq_ignore_ascii_case(name) {
            return Some(idx);
        }
        if contains_name_ci(SCOPE_BARRIERS, tag) {
            return None;
        }
    }
    None
}

/// Cheap, single-pass estimate of HTML open-tag nesting depth using a
/// name-matched tag stack.
///
/// Intentionally approximate — it does not build a full DOM or validate the
/// document, so it is not a substitute for ammonia's tree builder — but
/// unlike a naive open/close counter, it tracks tag *names*, so it cannot be
/// fooled by a run of mismatched closing tags (e.g. `("<div></x>")*n`, which
/// never actually closes any `<div>`, real HTML5 parsers included: an end
/// tag with no matching open element on the stack is simply ignored). It
/// also recognizes HTML void elements (`<br>`, `<img>`, ...), auto-closing
/// elements (`<li>`, `<p>`, ...), formatting elements (`<b>`, `<font>`, ...),
/// and scope-barrier elements (`<table>`, `<td>`, ...) so ordinary valid
/// HTML — image galleries, `<br>`-separated text, unclosed `<li>`/`<p>`
/// runs, tables, runs of unclosed inline formatting — is never misjudged as
/// pathologically nested, while genuinely deep nesting (including nesting
/// hidden behind a scope barrier) is never missed. An O(1) total-tag-count
/// backstop ([`MAX_TAGS_PER_FIELD`]) additionally bounds worst-case behavior
/// independent of how well the rest of this model matches html5ever (#438).
fn html_nesting_exceeds(html: &str, max_depth: usize) -> bool {
    let bytes = html.as_bytes();
    let mut stack: Vec<&[u8]> = Vec::new();
    let mut tag_count: usize = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let Some(rel_end) = bytes[i..].iter().position(|&b| b == b'>') else {
            break; // no closing '>' in the remainder: no more complete tags to scan
        };
        let inner = &bytes[i + 1..i + rel_end];
        i += rel_end + 1;

        if inner.first() == Some(&b'!') || inner.first() == Some(&b'?') {
            continue; // comment, doctype, or processing instruction: doesn't nest
        }

        tag_count += 1;
        if tag_count > MAX_TAGS_PER_FIELD {
            return true;
        }

        if inner.first() == Some(&b'/') {
            // Closing tag: only pops a *matching* open element (and anything
            // opened after it) that is actually in scope. An end tag with no
            // match in scope is ignored, exactly like html5ever's tree
            // builder — this is what keeps a run of bogus closing tags, or
            // one blocked by a scope barrier, from masking real nesting.
            let name = tag_name(&inner[1..]);
            if let Some(pos) = find_in_scope(&stack, name) {
                stack.truncate(pos);
            }
            continue;
        }

        let self_closing = inner.last() == Some(&b'/');
        let name = tag_name(if self_closing {
            &inner[..inner.len() - 1]
        } else {
            inner
        });

        if self_closing
            || contains_name_ci(VOID_ELEMENTS, name)
            || contains_name_ci(FORMATTING_ELEMENTS, name)
        {
            continue; // doesn't nest (or, for formatting elements, doesn't nest expensively)
        }

        if contains_name_ci(AUTO_CLOSE_ELEMENTS, name)
            && let Some(pos) = find_in_scope(&stack, name)
        {
            stack.truncate(pos);
        }

        stack.push(name);
        if stack.len() > max_depth {
            return true;
        }
    }
    false
}

/// Escape the characters that give HTML its structure, without parsing it.
///
/// O(n) regardless of input shape — the fallback used by `sanitize_html_bounded`
/// when `html_nesting_exceeds` rejects input as too deep to safely hand to
/// ammonia. No tag can survive this transform, so it is safe even though it
/// does not attempt to preserve any formatting.
fn escape_html_plain(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sanitizer_with(urls: UrlResolution) -> Sanitizer {
        Sanitizer::new(&ParserLimits::default(), urls, KeptTags::Safe)
    }

    fn sanitizer() -> Sanitizer {
        sanitizer_with(UrlResolution::Keep)
    }

    /// The copy is typed by guess, the content has its type from `content:encoded` (#802).
    #[test]
    fn a_summary_copied_from_content_takes_the_inner_base_that_content_does_not() {
        let xml = br#"<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/">
            <channel><link>http://l.org/</link><item><content:encoded>&lt;p
            xml:base="http://inner.org/"&gt;&lt;a href="p"&gt;x&lt;/a&gt;&lt;/p&gt;</content:encoded>
            </item></channel></rss>"#;
        let feed = crate::parse(xml).unwrap_or_default();
        let links_to = |value: Option<&str>, url: &str| {
            value.is_some_and(|value| value.contains(&format!("href=\"{url}\"")))
        };
        let entry = feed.entries.first();
        let summary = entry.and_then(|e| e.summary.as_deref());
        let detail = entry.and_then(|e| e.summary_detail.as_ref());
        let content = entry.and_then(|e| e.content.first());
        assert!(links_to(summary, "http://inner.org/p"), "{summary:?}");
        let detail = detail.map(|d| d.value.as_str());
        assert!(links_to(detail, "http://inner.org/p"), "{detail:?}");
        let content = content.map(|c| c.value.as_str());
        assert!(links_to(content, "http://l.org/p"), "{content:?}");
    }

    #[test]
    fn unwrapped_blocks_are_not_safe_tags() {
        for block in UNWRAPPED_BLOCKS {
            assert!(!SAFE_TAGS.contains(block), "{block}");
        }
    }

    fn has_markup_signal(value: &str) -> bool {
        markup_signal(value) != MarkupSignal::Plain
    }

    #[test]
    fn embedded_urls_are_not_joined_to_a_base_that_is_not_a_web_one() {
        let input = "<a href=\"p\">a</a><img src=\"i.png\">";
        for base in [
            "ssh://example.com/d/",
            "ftp://example.com/d/",
            "mailto:a@example.com",
        ] {
            let clean = sanitizer_with(UrlResolution::Resolve).clean(
                InnerBases::Ignored,
                input,
                Some(base),
            );
            assert!(clean.contains("href=\"p\""), "{base}: {clean}");
            assert!(clean.contains("src=\"i.png\""), "{base}: {clean}");
        }
    }

    #[test]
    fn embedded_fragments_are_kept_so_the_base_query_is_not_copied() {
        let input = "<a href=\"#fn1\">1</a><a href=\" #fn2\">2</a><a href=\"p#z\">p</a>";
        let base = Some("http://example.com/feed?auth=SECRET");
        let clean = sanitizer_with(UrlResolution::Resolve).clean(InnerBases::Ignored, input, base);
        assert!(clean.contains("href=\"#fn1\""), "{clean}");
        assert!(clean.contains("href=\" #fn2\""), "{clean}");
        assert!(clean.contains("href=\"http://example.com/p#z\""), "{clean}");
        assert!(!clean.contains("SECRET"), "{clean}");
    }

    #[test]
    fn embedded_references_emptied_by_the_url_parser_are_not_joined_to_the_base() {
        let base = Some("http://example.com/feed?auth=SECRET");
        for href in ["", " ", "&#1;", "&#9;&#10;", "&#13; &#31;", "&#1;#fn"] {
            let input = format!("<a href=\"{href}\">a</a>");
            let clean =
                sanitizer_with(UrlResolution::Resolve).clean(InnerBases::Ignored, &input, base);
            assert!(!clean.contains("SECRET"), "{href:?}: {clean}");
        }
    }

    #[test]
    fn markup_signal_reads_past_valueless_attributes_and_spaces_to_a_quoted_value() {
        for value in [
            "text <iframe allowfullscreen src=\"http://x",
            "text <img src = \"x",
            "text <img src =\"x",
            "text <iframe async defer\n src = 'x",
            "text <video controls / poster = \"x",
        ] {
            assert_eq!(markup_signal(value), MarkupSignal::Markup, "{value}");
        }
        for value in ["if x<b and c=d", "x<a then y = 2", "x<b and c = d"] {
            assert_eq!(markup_signal(value), MarkupSignal::Lookalike, "{value}");
        }
    }

    #[test]
    fn markup_signal_separates_lookalikes_from_markup() {
        for value in [
            "if x<y then z=1",
            "Vec<Title> guide",
            "the <svg> element",
            "a <script> tag",
            "Map<K-V>",
            "x<input",
            "i </3 this",
            "why <? not",
            "x<y src=1",
            "<img <b= x",
        ] {
            assert_eq!(markup_signal(value), MarkupSignal::Lookalike, "{value}");
        }
        for value in [
            "text <img src=\"x",
            "text <img/src=x",
            "text <iframe src=\"x",
            "text <VIDEO poster=x",
            "Vec<Title> <b>bold</b>",
        ] {
            assert_eq!(markup_signal(value), MarkupSignal::Markup, "{value}");
        }
    }

    #[test]
    fn markup_signal_scans_runs_of_openers_in_linear_time() {
        for opener in ["<a", "<img ", "<img /", "<b aaaa"] {
            let value = format!("{}{}=", opener.repeat(200_000), " ".repeat(200_000));
            markup_signal(&value);
        }
    }

    #[test]
    fn sanitize_pair_cleans_a_value_that_differs_from_its_text_detail() {
        let mut value = Some("<img src=x onerror=alert(1)>".to_string());
        let mut detail = Some(TextConstruct::text("plain"));
        sanitizer().pair(&mut value, &mut detail);
        assert!(!value.unwrap_or_default().contains("onerror"));
        assert_eq!(detail.map(|d| d.value).as_deref(), Some("plain"));
    }

    #[test]
    fn markup_signal_needs_a_tag_opener_or_a_complete_reference() {
        for markup in ["a</p>", "<!--", "<?x", "&amp;", "a &#38; b", "&#x3C;"] {
            assert!(has_markup_signal(markup), "{markup}");
        }
        for text in ["AT&T", "a < b", "x<1", "&#;", "&#x;", "&;", "x <", "& amp;"] {
            assert!(!has_markup_signal(text), "{text}");
        }
    }

    #[test]
    fn markup_signal_depends_on_whether_the_opener_is_closed() {
        for markup in [
            "<x-y>", "<t a=1", "<BASE", "a<ScRiPt", "<SVG/", "<title>", "a</", "</3", "<p>",
            "a<p >b", "<p/>", "<br>", "<BR/>", "<Hr />", "<wbr>",
        ] {
            assert!(has_markup_signal(markup), "{markup}");
        }
        for text in [
            "<P>", "<br", "<BASE>", "Box<U>", "<x-y", "<p", "x<img", "<a href", "<t>", "</3>",
            "</>", "<?>", "a=<b",
        ] {
            assert!(!has_markup_signal(text), "{text}");
        }
    }

    #[test]
    fn bracketed_email_with_a_hyphenated_domain_stays_plain() {
        for address in ["jane@my-company.com", "first.last@foo-bar.org"] {
            let title = format!("Re: patch from Jane <{address}>");
            let xml = format!(
                "<rss version=\"2.0\"><channel><item><title>{}</title></item></channel></rss>",
                title.replace('<', "&lt;").replace('>', "&gt;")
            );
            let parsed = crate::parse(xml.as_bytes());
            assert_eq!(
                parsed.ok().and_then(|feed| feed.entries[0].title.clone()),
                Some(title)
            );
        }
        assert!(has_markup_signal("<x-y> a@b"));
    }

    #[test]
    fn markup_signal_scan_is_linear() {
        for opener in ["<a", "<a-", "<a-@", "</3", "<?"] {
            let value = opener.repeat(500_000) + ">";
            has_markup_signal(&value);
            has_markup_signal(&opener.repeat(500_000));
        }
    }

    #[test]
    fn test_sanitize_removes_script() {
        let html = r"<p>Hello</p><script>alert('XSS')</script>";
        let clean = sanitize_html(html);
        assert!(!clean.contains("script"));
        assert!(clean.contains("Hello"));
    }

    #[test]
    fn test_sanitize_allows_safe_tags() {
        let html = r#"<p>Hello <b>world</b> <a href="http://example.com">link</a></p>"#;
        let clean = sanitize_html(html);
        assert!(clean.contains("<p>"));
        assert!(clean.contains("<b>"));
        assert!(clean.contains("<a"));
    }

    #[test]
    fn test_sanitize_removes_onclick() {
        let html = r#"<a href="/" onclick="alert('XSS')">Click</a>"#;
        let clean = sanitize_html(html);
        assert!(!clean.contains("onclick"));
        assert!(clean.contains("href"));
    }

    #[test]
    fn test_decode_entities() {
        assert_eq!(decode_entities("&lt;p&gt;"), "<p>");
        assert_eq!(decode_entities("&amp;"), "&");
        assert_eq!(decode_entities("&quot;"), "\"");
        assert_eq!(decode_entities("&#39;"), "'");
    }

    #[test]
    fn test_decode_numeric_entities() {
        assert_eq!(decode_entities("&#60;"), "<");
        assert_eq!(decode_entities("&#x3C;"), "<");
    }

    #[test]
    fn test_strip_tags() {
        let html = "<p>Hello <b>world</b></p>";
        assert_eq!(strip_tags(html), "Hello world");
    }

    #[test]
    fn test_xss_img_onerror() {
        let html = r#"<img src="x" onerror="alert('XSS')">"#;
        let clean = sanitize_html(html);
        assert!(!clean.contains("onerror"));
    }

    #[test]
    fn test_xss_javascript_url() {
        let html = r#"<a href="javascript:alert('XSS')">Click</a>"#;
        let clean = sanitize_html(html);
        assert!(!clean.contains("javascript:"));
    }

    #[test]
    fn test_xss_iframe() {
        let html = r#"<iframe src="http://evil.com"></iframe>"#;
        let clean = sanitize_html(html);
        assert!(!clean.contains("iframe"));
    }

    #[test]
    fn test_xss_data_url() {
        let html = r#"<a href="data:text/html,<script>alert('XSS')</script>">Click</a>"#;
        let clean = sanitize_html(html);
        assert!(!clean.contains("data:"));
    }

    #[test]
    fn test_sanitize_empty_string() {
        assert_eq!(sanitize_html(""), "");
    }

    #[test]
    fn test_sanitize_plain_text() {
        let text = "Plain text with no tags";
        assert_eq!(sanitize_html(text), text);
    }

    #[test]
    fn test_decode_entities_no_entities() {
        let text = "No entities here";
        assert_eq!(decode_entities(text), text);
    }

    #[test]
    fn test_strip_tags_nested() {
        let html = "<div><p>Hello <span><b>world</b></span></p></div>";
        assert_eq!(strip_tags(html), "Hello world");
    }

    #[test]
    fn test_sanitize_link_rel_attribute() {
        let html = r#"<a href="http://example.com">Link</a>"#;
        let clean = sanitize_html(html);
        assert!(clean.contains("nofollow"));
        assert!(clean.contains("noopener"));
        assert!(clean.contains("noreferrer"));
    }

    #[test]
    fn test_escape_html_plain_escapes_every_structural_character() {
        assert_eq!(escape_html_plain(r#"&<>"'a"#), "&amp;&lt;&gt;&quot;&#x27;a");
    }

    #[test]
    fn test_nesting_guard_limits_are_inclusive() {
        assert!(!html_nesting_exceeds("<div><div>", 2));
        assert!(html_nesting_exceeds("<div><div><div>", 2));
        assert!(!html_nesting_exceeds("<!a><?a><!b><?b>", 1));
        assert!(!html_nesting_exceeds(&"<br>".repeat(MAX_TAGS_PER_FIELD), 1));
        assert!(html_nesting_exceeds(
            &"<br>".repeat(MAX_TAGS_PER_FIELD + 1),
            1
        ));
    }

    #[test]
    fn test_digits_open_neither_tags_nor_references() {
        for value in ["a <1 = 2> b", "AT&3; T"] {
            assert!(!has_markup_signal(value), "{value}");
        }
    }

    #[test]
    fn test_sanitize_pair_keeps_a_differing_detail_apart() {
        let mut value = Some("<i>flat</i>".to_string());
        let mut detail = Some(TextConstruct {
            value: "<b>detail</b>".to_string(),
            content_type: TextType::Html,
            language: None,
            base: None,
            origin: TypeOrigin::Declared,
        });
        sanitizer().pair(&mut value, &mut detail);
        assert_eq!(value.as_deref(), Some("<i>flat</i>"));
        assert_eq!(detail.map(|d| d.value).as_deref(), Some("<b>detail</b>"));
    }
}
