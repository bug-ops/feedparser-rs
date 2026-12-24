//! JSON Feed parser (versions 1.0 and 1.1)
//!
//! Specification: <https://www.jsonfeed.org/version/1.1/>

mod extensions;
mod project;
mod resolve;

use crate::{
    ParserLimits,
    error::{FeedError, Result},
    parser::common::{MAX_INHERITED_AUTHOR_BYTES, MAX_LANGUAGE_TAG_LEN, inheritable_author_bytes},
    types::{
        Content, Enclosure, Entry, FeedMeta, FeedVersion, Image, LimitedCollectionExt, Link,
        ParseFrom, ParsedFeed, Person, Tag, TextConstruct,
    },
    util::{
        base_url::BaseUrlContext,
        date::parse_date,
        url_scheme::{SchemeClass, classify},
    },
};
use serde_json::Value;
use std::collections::HashMap;

/// Parse JSON Feed with default limits
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "format-specific entry point kept beside the options-based one used by dispatch"
    )
)]
pub fn parse_json_feed(data: &[u8]) -> Result<ParsedFeed> {
    parse_json_feed_with_limits(data, ParserLimits::default())
}

/// Parse JSON Feed with custom limits
pub fn parse_json_feed_with_limits(data: &[u8], limits: ParserLimits) -> Result<ParsedFeed> {
    parse_json_feed_with_base(data, limits, &BaseUrlContext::new())
}

/// [`parse_json_feed_with_limits`] for a document whose relative URLs resolve against `base`.
pub fn parse_json_feed_with_base(
    data: &[u8],
    limits: ParserLimits,
    base: &BaseUrlContext,
) -> Result<ParsedFeed> {
    limits
        .check_feed_size(data.len())
        .map_err(|e| FeedError::InvalidFormat(e.to_string()))?;

    let mut feed = ParsedFeed::new();

    let projected = project::project(data, &limits);
    let json = Value::Object(projected.fields);

    match json.get("version") {
        Some(Value::String(version)) => feed.version = feed_version(version, &mut feed),
        member => {
            let reason = match member {
                None | Some(Value::Null) => "Missing version field",
                Some(_) => "JSON Feed version is not a string",
            };
            feed.version = FeedVersion::Unknown;
            feed.bozo = true;
            feed.bozo_exception = Some(reason.to_string());
        }
    }

    if projected.mistyped_item_id {
        feed.bozo = true;
        feed.bozo_exception
            .get_or_insert_with(|| "JSON Feed item id has an unsupported type".to_string());
    }

    parse_feed_metadata(&json, &mut feed.feed, &limits);
    feed.feed.json_extensions = projected.extensions.into_map();

    feed.entries = projected.entries;
    // Before inheritance: a feed author is then resolved once, not once per entry, and the
    // inheritance cap counts the resolved bytes.
    resolve::resolve_urls(&mut feed.feed, &mut feed.entries, base);
    inherit_feed_defaults(&mut feed.entries, &json, &feed.feed);

    // Set last so it overrides the unknown-version message.
    if projected.entries_over_limit {
        feed.bozo = true;
        feed.bozo_exception = Some(format!(
            "Entry count exceeds limit of {}",
            limits.max_entries
        ));
    }

    // Set last: a break in the document explains the missing data better than any other message.
    if let Some(e) = projected.error {
        feed.bozo = true;
        feed.bozo_exception = Some(format!("JSON parse error: {e}"));
    }

    Ok(feed)
}

/// Maps the `version` member; an unknown one sets bozo on `feed`.
fn feed_version(version: &str, feed: &mut ParsedFeed) -> FeedVersion {
    match version {
        "https://jsonfeed.org/version/1" => FeedVersion::JsonFeed10,
        "https://jsonfeed.org/version/1.1" => FeedVersion::JsonFeed11,
        _ => {
            feed.bozo = true;
            feed.bozo_exception = Some(format!("Unknown JSON Feed version: {version}"));
            FeedVersion::Unknown
        }
    }
}

/// Applies the feed-level language and authors to entries that carry none. Runs after
/// all entries are built because `items` may precede `language` and `authors`.
fn inherit_feed_defaults(entries: &mut [Entry], json: &Value, feed: &FeedMeta) {
    let feed_lang = language_tag(json);

    // Over the cap no item inherits: the feed keeps its authors. Extensions are not
    // inherited: `inheritable_author_bytes` does not count them, so copying them into
    // every entry would multiply up to the whole extension budget by the entry count.
    let inheritable_authors: Vec<Person> =
        if inheritable_author_bytes(feed, None) <= MAX_INHERITED_AUTHOR_BYTES {
            feed.authors
                .iter()
                .map(|person| Person {
                    json_extensions: HashMap::new(),
                    ..person.clone()
                })
                .collect()
        } else {
            Vec::new()
        };

    for entry in entries {
        if entry.language.is_none()
            && let Some(lang) = feed_lang
        {
            set_entry_language(entry, lang);
        }

        // JSON Feed spec: inherit feed-level authors when entry has none
        if entry.authors.is_empty()
            && let Some(first) = inheritable_authors.first()
        {
            entry.authors.clone_from(&inheritable_authors);
            if entry.author.is_none() {
                entry.author.clone_from(&first.name);
                entry.author_detail = Some(first.clone());
            }
        }
    }
}

/// The `language` member of a feed or item, if it is a usable tag.
fn language_tag(json: &Value) -> Option<&str> {
    json.get("language")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= MAX_LANGUAGE_TAG_LEN)
}

/// Sets the language of an entry and of every text construct it carries.
fn set_entry_language(entry: &mut Entry, lang: &str) {
    entry.language = Some(lang.into());
    for detail in [&mut entry.title_detail, &mut entry.summary_detail]
        .into_iter()
        .flatten()
    {
        detail.language = Some(lang.into());
    }
    for content in &mut entry.content {
        content.language = Some(lang.into());
    }
}

/// Returns `true` if `key` matches the JSON Feed extension naming rule: `_`
/// followed by a letter (e.g. `_cast`). Near-miss keys (`_1foo`, bare `_`,
/// `__double`) are intentionally excluded per spec FR-006 — the naming rule is
/// prescriptive, and capturing non-conformant keys risks hoovering up
/// producer-internal junk instead of spec-sanctioned extensions.
fn is_json_extension_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next() == Some('_') && chars.next().is_some_and(char::is_alphabetic)
}

/// Whether a consumer may be handed `url` as a link; one rejected for its scheme is not
/// stored at all, so that it cannot stand in for a good one (#683).
fn is_linkable(url: &str) -> bool {
    classify(url) != SchemeClass::Unacceptable
}

/// The string member `key` of `object`, if it can be stored as a link.
fn link_member<'a>(object: &'a Value, key: &str) -> Option<&'a str> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|url| is_linkable(url))
}

/// The URL of a usable hub. The projection filters by it too, so capped hubs stay in step.
fn hub_url(hub: &Value) -> Option<&str> {
    hub.get("url")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty() && is_linkable(url))
}

/// Maps the feed members; the projection has already applied `max_text_length`.
fn parse_feed_metadata(json: &Value, feed: &mut FeedMeta, limits: &ParserLimits) {
    if let Some(title) = json.get("title").and_then(|v| v.as_str()) {
        feed.set_title(TextConstruct::text(title));
    }

    if let Some(url) = link_member(json, "home_page_url") {
        feed.link = Some(url.into());
    }

    if let Some(feed_url) = link_member(json, "feed_url") {
        let _ = feed.links.try_push_limited(
            Link::self_link(feed_url, "application/feed+json"),
            limits.max_links_per_feed,
        );
    }

    if let Some(description) = json.get("description").and_then(|v| v.as_str()) {
        feed.subtitle_detail = Some(TextConstruct::text(description));
        feed.subtitle = Some(description.to_string());
    }

    if let Some(icon) = json.get("icon").and_then(|v| v.as_str()) {
        feed.icon = Some(icon.into());
    }

    if let Some(favicon) = json.get("favicon").and_then(|v| v.as_str()) {
        feed.logo = Some(favicon.into());
    }

    parse_authors(
        json,
        &mut feed.author,
        &mut feed.author_detail,
        &mut feed.authors,
        limits,
    );
    feed.rejected_author_url_bytes = rejected_author_url_bytes(json, feed.authors.len());

    if let Some(language) = json.get("language").and_then(|v| v.as_str())
        && !language.is_empty()
        && language.len() <= MAX_LANGUAGE_TAG_LEN
    {
        feed.language = Some(language.into());
        // Propagate feed-level language to title and subtitle TextConstructs
        if let Some(detail) = &mut feed.title_detail {
            detail.language = Some(language.into());
        }
        if let Some(detail) = &mut feed.subtitle_detail {
            detail.language = Some(language.into());
        }
    }

    if let Some(expired) = json.get("expired").and_then(Value::as_bool)
        && expired
    {
        feed.ttl = Some("0".to_string());
    }

    if let Some(next_url) = json.get("next_url").and_then(|v| v.as_str())
        && !next_url.is_empty()
    {
        feed.next_url = Some(next_url.into());
    }

    if let Some(hubs) = json.get("hubs").and_then(|v| v.as_array()) {
        for hub in hubs {
            if let Some(url) = hub_url(hub) {
                let hub_type = hub
                    .get("type")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(Into::into);
                let mut link = Link::hub(url);
                link.link_type = hub_type;
                link.json_extensions = extension_members(hub);
                let _ = feed.links.try_push_limited(link, limits.max_links_per_feed);
            }
        }
    }
}

/// An entry and whether its `id` member had a type that cannot be an identifier.
struct ParsedItem {
    entry: Entry,
    id_is_mistyped: bool,
}

/// How an item's `id` member reads.
enum IdMember {
    Absent,
    Valid(String),
    Mistyped,
}

impl IdMember {
    /// Strings are kept, `null` reads as absent, anything else is mistyped. The projection
    /// has already turned a number into the string of its literal.
    fn from_member(member: Option<&Value>) -> Self {
        match member {
            None | Some(Value::Null) => Self::Absent,
            Some(Value::String(id)) => Self::Valid(id.clone()),
            Some(_) => Self::Mistyped,
        }
    }
}

fn parse_item(
    json: &Value,
    json_extensions: HashMap<String, Value>,
    limits: &ParserLimits,
) -> ParsedItem {
    let mut entry = Entry {
        json_extensions,
        ..Entry::default()
    };

    // Order is mandatory: group 1's and group 3's links share a `max_links_per_entry` cap,
    // so swapping them would change which links survive truncation on a capped feed.
    let id_is_mistyped = parse_item_identity(json, &mut entry, limits);
    parse_item_text(json, &mut entry, limits);
    parse_item_media_and_dates(json, &mut entry, limits);
    parse_authors(
        json,
        &mut entry.author,
        &mut entry.author_detail,
        &mut entry.authors,
        limits,
    );
    parse_item_tags(json, &mut entry, limits);

    if let Some(lang) = language_tag(json) {
        set_entry_language(&mut entry, lang);
    }

    ParsedItem {
        entry,
        id_is_mistyped,
    }
}

/// Parse item identity fields: id, url, `external_url`. Returns whether `id` was mistyped.
fn parse_item_identity(json: &Value, entry: &mut Entry, limits: &ParserLimits) -> bool {
    let mistyped = match IdMember::from_member(json.get("id")) {
        IdMember::Valid(id) => {
            entry.id = Some(id.into());
            false
        }
        IdMember::Absent => false,
        IdMember::Mistyped => true,
    };

    if let Some(url) = link_member(json, "url") {
        entry.link = Some(url.into());
        let _ = entry
            .links
            .try_push_limited(Link::alternate(url), limits.max_links_per_entry);
    }

    if let Some(external_url) = link_member(json, "external_url") {
        let _ = entry
            .links
            .try_push_limited(Link::related(external_url), limits.max_links_per_entry);
        entry.external_url = Some(external_url.into());
    }

    mistyped
}

/// Parse item text fields: title, `content_html`, `content_text`, summary.
fn parse_item_text(json: &Value, entry: &mut Entry, limits: &ParserLimits) {
    if let Some(title) = json.get("title").and_then(|v| v.as_str()) {
        entry.set_title(TextConstruct::text(title));
    }

    if let Some(content_html) = json.get("content_html").and_then(|v| v.as_str()) {
        let _ = entry.content.try_push_limited(
            Content {
                value: content_html.to_string(),
                content_type: Some("text/html".into()),
                language: None,
                base: None,
                src: None,
            },
            limits.max_content_blocks,
        );
    }

    if let Some(content_text) = json.get("content_text").and_then(|v| v.as_str()) {
        let _ = entry.content.try_push_limited(
            Content {
                value: content_text.to_string(),
                content_type: Some("text/plain".into()),
                language: None,
                base: None,
                src: None,
            },
            limits.max_content_blocks,
        );
    }

    if let Some(summary) = json.get("summary").and_then(|v| v.as_str()) {
        entry.set_summary(TextConstruct::text(summary));
    }
}

/// Parse item media and date fields: image, `banner_image`, `date_published`,
/// `date_modified`, attachments.
fn parse_item_media_and_dates(json: &Value, entry: &mut Entry, limits: &ParserLimits) {
    if let Some(image) = link_member(json, "image") {
        let _ = entry.links.try_push_limited(
            Link::enclosure(image, Some("image/*".into())),
            limits.max_links_per_entry,
        );
        let image = image.trim();
        if !image.is_empty() {
            entry.image = Some(Image::new(image.into()));
        }
    }

    if let Some(banner) = link_member(json, "banner_image")
        && !banner.is_empty()
    {
        let _ = entry
            .links
            .try_push_limited(Link::banner(banner), limits.max_links_per_entry);
    }

    if let Some(date_str) = json.get("date_published").and_then(|v| v.as_str()) {
        entry.published = parse_date(date_str);
        entry.published_str = Some(date_str.to_string());
    }

    if let Some(date_str) = json.get("date_modified").and_then(|v| v.as_str()) {
        entry.updated = parse_date(date_str);
        entry.updated_str = Some(date_str.to_string());
    }

    if let Some(attachments) = json.get("attachments").and_then(|v| v.as_array()) {
        for attachment in attachments {
            if let Some(enclosure) = parse_attachment(attachment) {
                let _ = entry
                    .enclosures
                    .try_push_limited(enclosure, limits.max_enclosures);
            }
        }
    }
}

/// Parse item tags.
fn parse_item_tags(json: &Value, entry: &mut Entry, limits: &ParserLimits) {
    if let Some(tags) = json.get("tags").and_then(|v| v.as_array()) {
        for tag_val in tags {
            if let Some(tag_str) = tag_val.as_str() {
                let _ = entry
                    .tags
                    .try_push_limited(Tag::new(tag_str), limits.max_tags);
            }
        }
    }
}

/// Unified author parsing for both feed and entry levels
///
/// Extracts authors from JSON Feed format (supports both "authors" array and legacy "author" object)
fn parse_authors(
    json: &Value,
    author: &mut Option<crate::types::SmallString>,
    author_detail: &mut Option<Person>,
    authors: &mut Vec<Person>,
    limits: &ParserLimits,
) {
    if let Some(authors_arr) = json.get("authors").and_then(Value::as_array) {
        for author_val in authors_arr {
            if let Some(parsed) = parse_person(author_val) {
                if author.is_none() && parsed.name.is_some() {
                    author.clone_from(&parsed.name);
                    *author_detail = Some(parsed.clone());
                }
                let _ = authors.try_push_limited(parsed, limits.max_authors);
            }
        }
    } else if let Some(parsed) = json.get("author").and_then(parse_person) {
        author.clone_from(&parsed.name);
        *author_detail = Some(parsed.clone());
        let _ = authors.try_push_limited(parsed, limits.max_authors);
    }
}

/// Length of the `url` and `avatar` members that the scheme check blanked in the first
/// `count` authors, which are the ones [`parse_authors`] stored.
fn rejected_author_url_bytes(json: &Value, count: usize) -> usize {
    let authors = json.get("authors").and_then(Value::as_array).map_or_else(
        || json.get("author").map_or(&[][..], std::slice::from_ref),
        Vec::as_slice,
    );
    authors
        .iter()
        .filter_map(Value::as_object)
        .take(count)
        .flat_map(|author| ["url", "avatar"].map(|key| author.get(key).and_then(Value::as_str)))
        .flatten()
        .filter(|url| !is_linkable(url))
        .map(str::len)
        .sum()
}

/// The `_`-prefixed members of a JSON Feed author, attachment or hub object, which the
/// projection has already bounded.
fn extension_members(object: &Value) -> HashMap<String, Value> {
    object
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| is_json_extension_key(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn parse_person(author: &Value) -> Option<Person> {
    let mut person = Person::parse_from(author)?;
    person.json_extensions = extension_members(author);
    Some(person)
}

fn parse_attachment(attachment: &Value) -> Option<Enclosure> {
    link_member(attachment, "url")?;
    let mut enclosure = Enclosure::parse_from(attachment)?;
    enclosure.json_extensions = extension_members(attachment);
    Some(enclosure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::text::truncate_to_length;

    #[test]
    fn test_blanked_urls_are_not_stored_as_links() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "t",
            "home_page_url": "javascript:x",
            "feed_url": "javascript:x",
            "hubs": [{"type": "a", "url": "javascript:x"}],
            "items": [{
                "id": "1",
                "url": "javascript:x",
                "external_url": "data:x",
                "image": "javascript:x",
                "banner_image": "vbscript:x",
                "attachments": [
                    {"url": "javascript:x", "mime_type": "a/b"},
                    {"url": "http://good.example/a", "mime_type": "a/b"}
                ]
            }]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.feed.link, None);
        assert!(feed.feed.links.is_empty());
        let entry = &feed.entries[0];
        assert_eq!(entry.link, None);
        assert_eq!(entry.external_url, None);
        assert!(entry.image.is_none());
        assert!(entry.links.is_empty());
        assert_eq!(entry.enclosures.len(), 1);
        assert_eq!(entry.enclosures[0].url.as_str(), "http://good.example/a");
    }

    #[test]
    fn test_blanked_attachments_do_not_count_towards_the_enclosure_cap() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "t",
            "items": [{"id": "1", "attachments": [
                {"url": "javascript:x"},
                {"url": "http://good.example/a"}
            ]}]
        }"#;
        let limits = ParserLimits {
            max_enclosures: 1,
            ..ParserLimits::default()
        };

        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        let enclosures = &feed.entries[0].enclosures;
        assert_eq!(enclosures.len(), 1);
        assert_eq!(enclosures[0].url.as_str(), "http://good.example/a");
    }

    #[test]
    fn test_parse_minimal_json_feed() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test Feed",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.version, FeedVersion::JsonFeed11);
        assert_eq!(feed.feed.title.as_deref(), Some("Test Feed"));
        assert!(!feed.bozo);
    }

    #[test]
    fn test_parse_json_feed_10() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1",
            "title": "Test Feed 1.0",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.version, FeedVersion::JsonFeed10);
    }

    #[test]
    fn test_parse_json_feed_with_items() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test Feed",
            "items": [
                {
                    "id": "1",
                    "title": "First Post",
                    "content_html": "<p>Hello world</p>",
                    "url": "https://example.com/1"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].id.as_deref(), Some("1"));
        assert_eq!(feed.entries[0].title.as_deref(), Some("First Post"));
        assert_eq!(
            feed.entries[0].link.as_deref(),
            Some("https://example.com/1")
        );
    }

    #[test]
    fn test_parse_json_feed_metadata() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Example Feed",
            "home_page_url": "https://example.com",
            "feed_url": "https://example.com/feed.json",
            "description": "Feed description",
            "icon": "https://example.com/icon.png",
            "favicon": "https://example.com/favicon.ico",
            "language": "en-US",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.feed.title.as_deref(), Some("Example Feed"));
        assert_eq!(feed.feed.link.as_deref(), Some("https://example.com"));
        assert_eq!(feed.feed.subtitle.as_deref(), Some("Feed description"));
        // icon (512x512 app icon) → feed.icon
        assert_eq!(
            feed.feed.icon.as_deref(),
            Some("https://example.com/icon.png")
        );
        // favicon (small browser icon) → feed.logo
        assert_eq!(
            feed.feed.logo.as_deref(),
            Some("https://example.com/favicon.ico")
        );
        assert_eq!(feed.feed.language.as_deref(), Some("en-US"));
    }

    #[test]
    fn test_parse_json_feed_with_authors() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "authors": [
                {"name": "John Doe", "url": "https://example.com/john"}
            ],
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.feed.author.as_deref(), Some("John Doe"));
        assert_eq!(feed.feed.authors.len(), 1);
        assert_eq!(
            feed.feed.authors[0].uri.as_deref(),
            Some("https://example.com/john")
        );
    }

    #[test]
    fn test_parse_item_with_dates() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "date_published": "2024-01-01T10:00:00Z",
                    "date_modified": "2024-01-02T12:00:00Z"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert!(feed.entries[0].published.is_some());
        assert!(feed.entries[0].updated.is_some());
    }

    #[test]
    fn test_parse_item_with_tags() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "tags": ["rust", "json", "feed"]
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.entries[0].tags.len(), 3);
        assert_eq!(feed.entries[0].tags[0].term, "rust");
    }

    #[test]
    fn test_parse_item_with_attachments() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "attachments": [
                        {
                            "url": "https://example.com/file.mp3",
                            "mime_type": "audio/mpeg",
                            "size_in_bytes": 12345
                        }
                    ]
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.entries[0].enclosures.len(), 1);
        assert_eq!(
            feed.entries[0].enclosures[0].url,
            "https://example.com/file.mp3"
        );
        assert_eq!(
            feed.entries[0].enclosures[0].enclosure_type.as_deref(),
            Some("audio/mpeg")
        );
        assert_eq!(
            feed.entries[0].enclosures[0].length.as_deref(),
            Some("12345")
        );
    }

    #[test]
    fn test_parse_invalid_json() {
        let json = b"not valid json";
        let feed = parse_json_feed(json).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
    }

    #[test]
    fn test_parse_missing_version() {
        let feed = parse_json_feed(br#"{"title": "Test"}"#).unwrap();
        assert!(feed.bozo);
        assert_eq!(
            feed.bozo_exception.as_deref(),
            Some("Missing version field")
        );
        assert_eq!(feed.version, FeedVersion::Unknown);
        assert_eq!(feed.feed.title.as_deref(), Some("Test"));
    }

    #[test]
    fn test_parse_non_string_version() {
        for (version, reason) in [
            ("1", "JSON Feed version is not a string"),
            ("true", "JSON Feed version is not a string"),
            ("[1]", "JSON Feed version is not a string"),
            (r#"{"a":1}"#, "JSON Feed version is not a string"),
            ("null", "Missing version field"),
        ] {
            let json = format!(r#"{{"version":{version},"title":"Test"}}"#);
            let feed = parse_json_feed(json.as_bytes()).unwrap();
            assert!(feed.bozo, "{version}");
            assert_eq!(feed.bozo_exception.as_deref(), Some(reason), "{version}");
            assert_eq!(feed.version, FeedVersion::Unknown, "{version}");
        }
    }

    #[test]
    fn test_parse_unknown_version() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/9.9",
            "title": "Test",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
        assert_eq!(feed.version, FeedVersion::Unknown);
    }

    #[test]
    fn test_respects_max_entries_limit() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {"id": "1"},
                {"id": "2"},
                {"id": "3"},
                {"id": "4"},
                {"id": "5"}
            ]
        }"#;

        let limits = ParserLimits {
            max_entries: 3,
            ..ParserLimits::default()
        };

        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        assert_eq!(feed.entries.len(), 3);
        assert!(feed.bozo);
    }

    #[test]
    fn test_truncate_to_length() {
        assert_eq!(truncate_to_length("hello", 10), "hello");
        assert_eq!(truncate_to_length("hello world", 5), "hello");
        assert_eq!(truncate_to_length("", 10), "");
    }

    #[test]
    fn test_parse_json_feed_next_url() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "next_url": "https://example.com/feed.json?page=2",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(
            feed.feed.next_url.as_deref(),
            Some("https://example.com/feed.json?page=2")
        );
        assert!(!feed.bozo);
    }

    #[test]
    fn test_parse_json_feed_next_url_absent() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert!(feed.feed.next_url.is_none());
    }

    #[test]
    fn test_parse_json_feed_next_url_empty_string() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "next_url": "",
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert!(feed.feed.next_url.is_none());
    }

    #[test]
    fn test_parse_json_feed_next_url_null() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "next_url": null,
            "items": []
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert!(feed.feed.next_url.is_none());
    }

    #[test]
    fn test_parse_next_url_respects_text_limit() {
        let long_url = "https://example.com/".to_string() + &"a".repeat(10_000);
        let json = format!(
            r#"{{
                "version": "https://jsonfeed.org/version/1.1",
                "title": "Test",
                "next_url": "{long_url}",
                "items": []
            }}"#
        );

        let limits = ParserLimits {
            max_text_length: 100,
            ..ParserLimits::default()
        };
        let feed = parse_json_feed_with_limits(json.as_bytes(), limits).unwrap();
        assert!(feed.feed.next_url.is_none());
    }

    #[test]
    fn test_parse_item_banner_image() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "banner_image": "https://example.com/banner.jpg"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let banner = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("banner"));
        assert!(banner.is_some());
        assert_eq!(
            banner.unwrap().href.as_str(),
            "https://example.com/banner.jpg"
        );
    }

    #[test]
    fn test_parse_item_banner_image_absent() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [{"id": "1"}]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let banner = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("banner"));
        assert!(banner.is_none());
    }

    #[test]
    fn test_parse_item_banner_image_empty_string() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [{"id": "1", "banner_image": ""}]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let banner = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("banner"));
        assert!(banner.is_none());
    }

    #[test]
    fn test_parse_item_image_and_banner_image() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "image": "https://example.com/image.jpg",
                    "banner_image": "https://example.com/banner.jpg"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let enclosure = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("enclosure"));
        let banner = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("banner"));
        assert!(enclosure.is_some());
        assert!(banner.is_some());
        assert_eq!(
            enclosure.unwrap().href.as_str(),
            "https://example.com/image.jpg"
        );
        assert_eq!(
            banner.unwrap().href.as_str(),
            "https://example.com/banner.jpg"
        );
    }

    #[test]
    fn test_parse_item_external_url() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "external_url": "https://example.com/original"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(
            feed.entries[0].external_url.as_deref(),
            Some("https://example.com/original")
        );
        // Also stored as a related link for backward compat
        let related = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("related"));
        assert!(related.is_some());
    }

    #[test]
    fn test_parse_item_language() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "title": "Hello",
                    "language": "de"
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.entries[0].language.as_deref(), Some("de"));
    }

    #[test]
    fn test_parse_attachment_title_and_duration() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [
                {
                    "id": "1",
                    "attachments": [
                        {
                            "url": "https://example.com/audio.mp3",
                            "mime_type": "audio/mpeg",
                            "title": "Episode 1",
                            "duration_in_seconds": 7200
                        }
                    ]
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let enc = &feed.entries[0].enclosures[0];
        assert_eq!(enc.title.as_deref(), Some("Episode 1"));
        assert_eq!(enc.duration.as_deref(), Some("7200"));
    }

    #[test]
    fn test_parse_author_avatar() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "authors": [
                {
                    "name": "Jane Doe",
                    "url": "https://example.com/jane",
                    "avatar": "https://example.com/jane/avatar.png"
                }
            ],
            "items": [
                {
                    "id": "1",
                    "authors": [
                        {
                            "name": "John Doe",
                            "avatar": "https://example.com/john/avatar.jpg"
                        }
                    ]
                }
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(
            feed.feed.authors[0].avatar.as_deref(),
            Some("https://example.com/jane/avatar.png")
        );
        assert_eq!(
            feed.entries[0].authors[0].avatar.as_deref(),
            Some("https://example.com/john/avatar.jpg")
        );
        assert!(!feed.bozo);
    }

    #[test]
    fn test_json_feed_level_language_propagates_to_item_constructs() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Feed",
            "language": "de",
            "items": [
                {
                    "id": "1",
                    "title": "Artikel",
                    "content_html": "<p>Inhalt</p>",
                    "summary": "Kurz"
                }
            ]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            entry.summary_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(entry.content[0].language.as_deref(), Some("de"));
    }

    #[test]
    fn test_json_item_language_overrides_feed_language() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Feed",
            "language": "de",
            "items": [
                {
                    "id": "1",
                    "title": "Titre",
                    "language": "fr"
                }
            ]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("fr")
        );
        assert_eq!(entry.language.as_deref(), Some("fr"));
    }

    #[test]
    fn test_json_feed_language_on_feed_title_detail() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Feed Titel",
            "description": "Beschreibung",
            "language": "de",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            feed.feed
                .subtitle_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("de")
        );
    }

    #[test]
    fn test_entry_inherits_feed_authors_when_none() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "authors": [{"name": "Feed Author"}],
            "items": [
                {"id": "1"},
                {"id": "2", "authors": [{"name": "Item Author"}]}
            ]
        }"#;

        let feed = parse_json_feed(json).unwrap();
        // Item without authors inherits from feed
        assert_eq!(
            feed.entries[0].author.as_deref(),
            Some("Feed Author"),
            "entry without authors should inherit feed-level author"
        );
        assert_eq!(feed.entries[0].authors.len(), 1);
        // Item with its own authors does NOT inherit
        assert_eq!(
            feed.entries[1].author.as_deref(),
            Some("Item Author"),
            "entry with own authors should not be overridden"
        );
        assert_eq!(feed.entries[1].authors.len(), 1);
        assert!(!feed.bozo);
    }

    #[test]
    fn test_json_no_language_yields_none() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Feed",
            "items": [{"id": "1", "title": "Entry"}]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.title_detail.as_ref().unwrap().language.is_none());
        assert!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .is_none()
        );
    }

    #[test]
    fn test_parse_json_feed_hubs_basic() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "hubs": [{"type": "WebSub", "url": "https://hub.example.com/"}],
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        let hub_links: Vec<_> = feed
            .feed
            .links
            .iter()
            .filter(|l| l.rel.as_deref() == Some("hub"))
            .collect();
        assert_eq!(hub_links.len(), 1);
        assert_eq!(hub_links[0].href, "https://hub.example.com/");
        assert_eq!(hub_links[0].link_type.as_deref(), Some("WebSub"));
    }

    #[test]
    fn test_parse_json_feed_hubs_multiple() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "hubs": [
                {"type": "WebSub", "url": "https://hub1.example.com/"},
                {"type": "WebSub", "url": "https://hub2.example.com/"}
            ],
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        let hub_links: Vec<_> = feed
            .feed
            .links
            .iter()
            .filter(|l| l.rel.as_deref() == Some("hub"))
            .collect();
        assert_eq!(hub_links.len(), 2);
        assert_eq!(hub_links[0].href, "https://hub1.example.com/");
        assert_eq!(hub_links[1].href, "https://hub2.example.com/");
    }

    #[test]
    fn test_parse_json_feed_hub_without_type() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "hubs": [{"url": "https://hub.example.com/"}],
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        let hub = feed
            .feed
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("hub"))
            .unwrap();
        assert_eq!(hub.href, "https://hub.example.com/");
        assert!(hub.link_type.is_none());
    }

    #[test]
    fn test_parse_json_feed_hub_missing_url_skipped() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "hubs": [{"type": "WebSub"}],
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(
            !feed
                .feed
                .links
                .iter()
                .any(|l| l.rel.as_deref() == Some("hub"))
        );
    }

    #[test]
    fn test_parse_json_feed_hubs_non_array_ignored() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "hubs": "not-an-array",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(
            !feed
                .feed
                .links
                .iter()
                .any(|l| l.rel.as_deref() == Some("hub"))
        );
    }

    #[test]
    fn test_parse_json_feed_no_hubs_array() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(
            !feed
                .feed
                .links
                .iter()
                .any(|l| l.rel.as_deref() == Some("hub"))
        );
    }

    #[test]
    fn test_json_feed_level_extension_captured() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_cast": {"subcategory": "Tech News"},
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.feed.json_extensions["_cast"]["subcategory"],
            "Tech News"
        );
    }

    #[test]
    fn test_json_item_level_extension_captured() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [{"id": "1", "_explicit": true}]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.entries[0].json_extensions["_explicit"], true);
    }

    #[test]
    fn test_json_extensions_absent_are_empty() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [{"id": "1"}]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions.is_empty());
        assert!(feed.entries[0].json_extensions.is_empty());
    }

    #[test]
    fn test_json_extension_near_miss_keys_not_captured() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_1foo": "not captured",
            "_": "not captured",
            "__double": "not captured",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions.is_empty());
    }

    #[test]
    fn test_json_extension_non_object_values_captured_as_is() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_null": null,
            "_array": [1, 2, 3],
            "_number": 42,
            "_string": "hello",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions["_null"].is_null());
        assert_eq!(
            feed.feed.json_extensions["_array"],
            serde_json::json!([1, 2, 3])
        );
        assert_eq!(feed.feed.json_extensions["_number"], 42);
        assert_eq!(feed.feed.json_extensions["_string"], "hello");
    }

    #[test]
    fn test_json_extension_max_count_limit() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_a": 1, "_b": 2, "_c": 3, "_d": 4, "_e": 5,
            "items": []
        }"#;
        let limits = ParserLimits {
            max_json_extensions: 2,
            ..ParserLimits::default()
        };
        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.json_extensions.len(), 2);
    }

    #[test]
    fn test_json_extension_oversized_value_dropped() {
        let big_value = "x".repeat(1000);
        let json = format!(
            r#"{{
                "version": "https://jsonfeed.org/version/1.1",
                "title": "Test",
                "_big": "{big_value}",
                "items": []
            }}"#
        );
        let limits = ParserLimits {
            max_text_length: 100,
            ..ParserLimits::default()
        };
        let feed = parse_json_feed_with_limits(json.as_bytes(), limits).unwrap();
        assert!(!feed.bozo);
        assert!(!feed.feed.json_extensions.contains_key("_big"));
    }

    #[test]
    fn test_json_extension_same_key_feed_and_item_independent() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_shared": "feed-value",
            "items": [{"id": "1", "_shared": "item-value"}]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.json_extensions["_shared"], "feed-value");
        assert_eq!(feed.entries[0].json_extensions["_shared"], "item-value");
    }

    #[test]
    fn test_json_extension_duplicate_key_keeps_last_occurrence() {
        // serde_json's Map insert overwrites on duplicate keys during
        // deserialization; extraction never sees the earlier value.
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "_dup": "first",
            "_dup": "second",
            "items": []
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.json_extensions["_dup"], "second");
    }

    #[test]
    fn test_json_extension_items_with_non_object_elements() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [1, 2]
        }"#;
        let feed = parse_json_feed(json).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.entries.len(), 2);
        assert!(feed.entries[0].json_extensions.is_empty());
        assert!(feed.entries[1].json_extensions.is_empty());
    }

    #[test]
    fn test_json_extension_rss_fixture_stays_empty() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Example RSS Feed</title>
    <item>
      <title>First Item</title>
      <guid>http://example.com/item1</guid>
    </item>
  </channel>
</rss>"#;
        let feed = crate::parser::rss::parse_rss20(xml).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions.is_empty());
        assert!(feed.entries[0].json_extensions.is_empty());
    }

    #[test]
    fn test_json_extension_atom_fixture_stays_empty() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Example Atom Feed</title>
  <id>http://example.com/feed</id>
  <updated>2024-12-14T10:00:00Z</updated>
  <entry>
    <title>First Entry</title>
    <id>http://example.com/entry1</id>
    <updated>2024-12-14T09:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = crate::parser::atom::parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions.is_empty());
        assert!(feed.entries[0].json_extensions.is_empty());
    }

    #[test]
    fn test_json_extension_deeply_nested_value_near_recursion_bound() {
        // Pins the assumption documented in `json/extensions.rs`: serde_json's
        // 128-level recursion limit during initial deserialization already bounds
        // any captured subtree, so no additional nesting check is needed here.
        let depth = 120;
        let nested = "[".repeat(depth) + &"]".repeat(depth);
        let json = format!(
            r#"{{
                "version": "https://jsonfeed.org/version/1.1",
                "title": "Test",
                "_deep": {nested},
                "items": []
            }}"#
        );
        let feed = parse_json_feed(json.as_bytes()).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.json_extensions.contains_key("_deep"));
    }

    #[test]
    fn test_json_extension_nesting_past_recursion_bound_sets_bozo_without_panic() {
        // Pins the other side of the same assumption: past serde_json's 128-level
        // recursion limit, initial deserialization itself fails (caught by the
        // existing JSON-parse-error bozo path), so no panic or stack overflow ever
        // reaches extension capture in the first place.
        let depth = 200;
        let nested = "[".repeat(depth) + &"]".repeat(depth);
        let json = format!(
            r#"{{
                "version": "https://jsonfeed.org/version/1.1",
                "title": "Test",
                "_deep": {nested},
                "items": []
            }}"#
        );
        let feed = parse_json_feed(json.as_bytes()).unwrap();
        assert!(feed.bozo);
        assert!(feed.feed.json_extensions.is_empty());
    }

    #[test]
    fn test_expired_sets_zero_ttl() {
        let json = br#"{"version": "https://jsonfeed.org/version/1.1", "expired": true}"#;

        let feed = parse_json_feed(json).unwrap();
        assert_eq!(feed.feed.ttl.as_deref(), Some("0"));
    }

    #[test]
    fn test_late_feed_language_and_authors_apply_to_entries() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "items": [{"title": "t", "summary": "s", "content_text": "c"}, 5],
            "authors": [{"name": "Feed Author"}],
            "language": "de"
        }"#;

        let feed = parse_json_feed(json).unwrap();
        let entry = &feed.entries[0];
        assert_eq!(entry.language.as_deref(), Some("de"));
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            entry.summary_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(entry.content[0].language.as_deref(), Some("de"));
        for entry in &feed.entries {
            assert_eq!(entry.author.as_deref(), Some("Feed Author"));
        }
    }

    #[test]
    fn test_duplicate_members_keep_last_occurrence() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "first",
            "title": 5,
            "items": [{"id": "1"}, {"id": "2"}],
            "items": [{"id": "3", "id": "4"}]
        }"#;
        let limits = ParserLimits {
            max_entries: 1,
            ..ParserLimits::default()
        };

        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        assert!(feed.feed.title.is_none());
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].id.as_deref(), Some("4"));
        assert!(!feed.bozo);
    }

    #[test]
    fn test_invalid_value_past_entry_limit_keeps_data_read_before_it() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Test",
            "items": [{"id": "1"}, {"x": "\ud800"}]
        }"#;
        let limits = ParserLimits {
            max_entries: 1,
            ..ParserLimits::default()
        };

        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        assert!(feed.bozo);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.feed.title.as_deref(), Some("Test"));
    }

    #[test]
    fn test_break_before_version_keeps_data_with_unknown_version() {
        let json = br#"{"title":"Feed","items":[{"id":"a"},{"id":"b"}"#;

        let feed = parse_json_feed_with_limits(json, ParserLimits::default()).unwrap();
        assert!(feed.bozo);
        assert_eq!(feed.version, FeedVersion::Unknown);
        assert_eq!(feed.feed.title.as_deref(), Some("Feed"));
        assert_eq!(feed.entries.len(), 2);
    }

    #[test]
    fn test_named_author_past_cap_still_sets_author() {
        let json = br#"{
            "version": "https://jsonfeed.org/version/1.1",
            "authors": [{}, {}, {"name": "late"}]
        }"#;
        let limits = ParserLimits {
            max_authors: 1,
            ..ParserLimits::default()
        };

        let feed = parse_json_feed_with_limits(json, limits).unwrap();
        assert_eq!(feed.feed.author.as_deref(), Some("late"));
        assert_eq!(feed.feed.authors.len(), 1);
    }

    #[test]
    fn test_every_copied_string_is_bounded() {
        let long = "0123456789";
        let json = format!(
            r#"{{"version":"https://jsonfeed.org/version/1.1","feed_url":"{long}",
                "authors":[{{"name":"{long}","url":"{long}","avatar":"{long}"}}],
                "_{long}":1,
                "items":[{{"id":"{long}","url":"{long}","external_url":"{long}",
                    "image":"{long}","banner_image":"{long}",
                    "date_published":"{long}","date_modified":"{long}","tags":["{long}"],
                    "attachments":[{{"url":"{long}"}},{{"url":"ok","mime_type":"{long}","title":"{long}"}}]}}]}}"#
        );
        let limits = ParserLimits {
            max_text_length: 5,
            ..ParserLimits::default()
        };
        let feed = parse_json_feed_with_limits(json.as_bytes(), limits).unwrap();

        assert!(!feed.bozo);
        assert_eq!(feed.version, FeedVersion::JsonFeed11);
        assert!(feed.feed.links.is_empty());
        assert!(feed.feed.json_extensions.is_empty());
        assert_eq!(feed.feed.author.as_deref(), Some("01234"));
        assert_eq!(feed.feed.authors[0].uri, None);
        assert_eq!(feed.feed.authors[0].avatar, None);

        let entry = &feed.entries[0];
        assert_eq!(entry.id, None);
        assert_eq!(entry.link, None);
        assert_eq!(entry.external_url, None);
        assert!(entry.links.is_empty());
        assert_eq!(entry.published_str, None);
        assert_eq!(entry.updated_str, None);
        assert_eq!(entry.tags[0].term, "01234");
        assert_eq!(entry.enclosures.len(), 1);
        assert_eq!(entry.enclosures[0].enclosure_type, None);
        assert_eq!(entry.enclosures[0].title.as_deref(), Some("01234"));
    }

    #[test]
    fn test_strings_of_exactly_max_text_length_are_kept() {
        let json = br#"{"version":"https://jsonfeed.org/version/1.1",
            "items":[{"id":"01234","url":"abcde","title":"fghij"}]}"#;
        let limits = ParserLimits {
            max_text_length: 5,
            ..ParserLimits::default()
        };
        let feed = parse_json_feed_with_limits(json, limits).unwrap();

        let entry = &feed.entries[0];
        assert_eq!(entry.id.as_deref(), Some("01234"));
        assert_eq!(entry.link.as_deref(), Some("abcde"));
        assert_eq!(entry.title.as_deref(), Some("fghij"));
    }

    #[test]
    fn test_overlong_version_is_truncated_in_bozo_exception() {
        let json = format!(r#"{{"version":"{}","items":[]}}"#, "v".repeat(100));
        let feed = parse_json_feed(json.as_bytes()).unwrap();

        assert!(feed.bozo);
        assert_eq!(feed.version, FeedVersion::Unknown);
        assert_eq!(
            feed.bozo_exception,
            Some(format!("Unknown JSON Feed version: {}", "v".repeat(64)))
        );
    }
}
