/// Dublin Core Metadata Element Set (DCMES)
///
/// Namespace: <http://purl.org/dc/elements/1.1/>
/// Prefix: dc
///
/// This module provides parsing support for Dublin Core elements commonly
/// found in RSS 1.0 and other feeds.
///
/// Common mappings:
/// - `dc:creator` → author
/// - `dc:date` → updated/published
/// - `dc:subject` → tags
/// - `dc:description` → subtitle/summary
/// - `dc:publisher` → publisher
/// - `dc:rights` → rights
/// - `dc:title` → title (fallback if RSS/Atom title not present)
/// - `dc:language` → language
/// - `dc:identifier` → id (fallback)
use crate::types::{Entry, EntryField, FeedField, FeedMeta, LimitedCollectionExt, Person, Tag};
use crate::{
    ParserLimits,
    parser::{guessed_construct, push_tag},
    util::date::parse_date,
};

/// Dublin Core namespace URI
pub const DC_NAMESPACE: &str = "http://purl.org/dc/elements/1.1/";

/// Whether a fallback element may still supply the field: unset or only set empty.
fn is_vacant(value: Option<&str>) -> bool {
    value.is_none_or(str::is_empty)
}

/// Handle Dublin Core element at feed level
///
/// # Arguments
///
/// * `element` - Local name of the element (without namespace prefix)
/// * `text` - Text content of the element
/// * `feed` - Feed metadata to update
/// * `limits` - Collection caps; items beyond them are dropped silently
///
/// An empty `text` changes nothing.
pub fn handle_feed_element(element: &str, text: &str, feed: &mut FeedMeta, limits: &ParserLimits) {
    handle_feed_element_in(element, text, feed, limits, None);
}

/// [`handle_feed_element`] for an element read where `base` is in effect.
pub(crate) fn handle_feed_element_in(
    element: &str,
    text: &str,
    feed: &mut FeedMeta,
    limits: &ParserLimits,
    base: Option<&str>,
) {
    if text.is_empty() {
        return;
    }
    match element {
        "creator" => {
            // dc:creator → author (always overrides)
            feed.author = Some(text.into());
            // Store in dc_creator field
            feed.dc_creator = Some(text.into());
            // Also add to authors list
            feed.authors
                .try_push_limited(Person::from_name(text), limits.max_authors);
        }
        "date" => {
            if let Some(dt) = parse_date(text) {
                if feed.published.is_none() {
                    feed.published = Some(dt);
                    feed.published_str = Some(text.to_string());
                }
                // dc:date → updated (always overrides pubDate promotion)
                feed.updated = Some(dt);
                feed.updated_str = Some(text.to_string());
            }
        }
        "subject" => {
            // dc:subject → tags
            push_tag(&mut feed.tags, Tag::new(text), limits.max_tags);
        }
        "description" if is_vacant(feed.subtitle.as_deref()) => {
            feed.set_subtitle(guessed_construct(text.to_string(), base));
        }
        "publisher" => {
            if is_vacant(feed.publisher.as_deref()) {
                feed.publisher = Some(text.into());
            }
            feed.dc_publisher = Some(text.into());
        }
        "rights" => {
            if is_vacant(feed.rights.as_deref()) {
                feed.set_rights(guessed_construct(text.to_string(), base));
            }
            feed.bases.set(FeedField::DcRights, text, base);
            feed.dc_rights = Some(text.to_string());
        }
        "title" if is_vacant(feed.title.as_deref()) => {
            feed.set_title(guessed_construct(text.to_string(), base));
        }
        "language" if is_vacant(feed.language.as_deref()) => {
            feed.language = Some(text.into());
        }
        "identifier" if is_vacant(feed.id.as_deref()) => {
            feed.id = Some(text.to_string());
        }
        "contributor" => {
            // dc:contributor → contributors
            feed.contributors
                .try_push_limited(Person::from_name(text), limits.max_contributors);
        }
        _ => {
            // Ignore unknown DC elements (source, type, format, coverage, etc.)
        }
    }
}

/// Handle Dublin Core element at entry level
///
/// # Arguments
///
/// * `element` - Local name of the element (without namespace prefix)
/// * `text` - Text content of the element
/// * `entry` - Entry to update
/// * `limits` - Collection caps; items beyond them are dropped silently
///
/// An empty `text` changes nothing.
pub fn handle_entry_element(element: &str, text: &str, entry: &mut Entry, limits: &ParserLimits) {
    handle_entry_element_in(element, text, entry, limits, None);
}

/// [`handle_entry_element`] for an element read where `base` is in effect.
pub(crate) fn handle_entry_element_in(
    element: &str,
    text: &str,
    entry: &mut Entry,
    limits: &ParserLimits,
    base: Option<&str>,
) {
    if text.is_empty() {
        return;
    }
    match element {
        "creator" => {
            // dc:creator takes precedence over <author>; reconciled at </item>
            entry.dc_creator = Some(text.into());
            entry
                .authors
                .try_push_limited(Person::from_name(text), limits.max_authors);
        }
        "date" => {
            if let Some(dt) = parse_date(text) {
                entry.dc_date = Some(dt);
                if entry.published.is_none() {
                    entry.published = Some(dt);
                    entry.published_str = Some(text.to_string());
                }
                // dc:date is more authoritative than pubDate for updated; always override
                entry.updated = Some(dt);
                entry.updated_str = Some(text.to_string());
            }
        }
        "subject" => {
            entry
                .dc_subject
                .try_push_limited(text.to_string(), limits.max_tags);
            push_tag(&mut entry.tags, Tag::new(text), limits.max_tags);
        }
        "description" if is_vacant(entry.summary.as_deref()) => {
            entry.set_summary(guessed_construct(text.to_string(), base));
        }
        "title" if is_vacant(entry.title.as_deref()) => {
            entry.set_title(guessed_construct(text.to_string(), base));
        }
        "identifier" if is_vacant(entry.id.as_deref()) => {
            entry.id = Some(text.into());
        }
        "contributor" => {
            entry
                .contributors
                .try_push_limited(Person::from_name(text), limits.max_contributors);
        }
        "rights" => {
            if is_vacant(entry.rights.as_deref()) {
                entry.set_rights(guessed_construct(text.to_string(), base));
            }
            entry.bases.set(EntryField::DcRights, text, base);
            entry.dc_rights = Some(text.to_string());
        }
        _ => {
            // Ignore unknown DC elements
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dc_creator_feed() {
        let mut feed = FeedMeta::default();
        handle_feed_element("creator", "John Doe", &mut feed, &ParserLimits::default());

        assert_eq!(feed.author.as_deref(), Some("John Doe"));
        assert_eq!(feed.authors.len(), 1);
        assert_eq!(feed.authors[0].name.as_deref(), Some("John Doe"));
    }

    #[test]
    fn test_dc_multiple_creators() {
        let mut feed = FeedMeta::default();
        handle_feed_element("creator", "Alice", &mut feed, &ParserLimits::default());
        handle_feed_element("creator", "Bob", &mut feed, &ParserLimits::default());

        // Last dc:creator wins (always overrides)
        assert_eq!(feed.author.as_deref(), Some("Bob"));
        // Both are in authors list
        assert_eq!(feed.authors.len(), 2);
    }

    #[test]
    fn test_dc_date() {
        let mut feed = FeedMeta::default();
        handle_feed_element(
            "date",
            "2024-01-15T10:30:00Z",
            &mut feed,
            &ParserLimits::default(),
        );

        assert!(feed.updated.is_some());
    }

    #[test]
    fn test_dc_subject() {
        let mut feed = FeedMeta::default();
        handle_feed_element("subject", "Technology", &mut feed, &ParserLimits::default());
        handle_feed_element(
            "subject",
            "Programming",
            &mut feed,
            &ParserLimits::default(),
        );

        assert_eq!(feed.tags.len(), 2);
        assert_eq!(feed.tags[0].term, "Technology");
        assert_eq!(feed.tags[1].term, "Programming");
    }

    #[test]
    fn test_dc_description() {
        let mut feed = FeedMeta::default();
        handle_feed_element(
            "description",
            "Test description",
            &mut feed,
            &ParserLimits::default(),
        );

        assert_eq!(feed.subtitle.as_deref(), Some("Test description"));
    }

    #[test]
    fn test_dc_fallback_title() {
        let mut feed = FeedMeta::default();
        handle_feed_element("title", "DC Title", &mut feed, &ParserLimits::default());

        assert_eq!(feed.title.as_deref(), Some("DC Title"));

        // Set RSS title - should not be overwritten by DC
        feed.title = Some("RSS Title".to_string());
        handle_feed_element("title", "DC Title 2", &mut feed, &ParserLimits::default());

        assert_eq!(feed.title.as_deref(), Some("RSS Title"));
    }

    #[test]
    fn test_entry_dc_elements() {
        let mut entry = Entry::default();

        handle_entry_element("creator", "Jane Doe", &mut entry, &ParserLimits::default());
        handle_entry_element("subject", "Tech", &mut entry, &ParserLimits::default());
        handle_entry_element(
            "description",
            "Entry summary",
            &mut entry,
            &ParserLimits::default(),
        );

        // dc:creator is stored in dc_creator; entry.author is reconciled at </item> in rss.rs
        assert_eq!(entry.dc_creator.as_deref(), Some("Jane Doe"));
        assert_eq!(entry.tags.len(), 1);
        assert_eq!(entry.summary.as_deref(), Some("Entry summary"));
    }

    #[test]
    fn test_entry_updated_and_published_from_dc_date() {
        let mut entry = Entry::default();
        handle_entry_element(
            "date",
            "2024-01-15T10:30:00Z",
            &mut entry,
            &ParserLimits::default(),
        );

        assert!(entry.updated.is_some());
        assert!(entry.published.is_some());
    }

    fn feed_fallbacks(feed: &FeedMeta) -> [Option<&str>; 6] {
        [
            feed.title.as_deref(),
            feed.subtitle.as_deref(),
            feed.publisher.as_deref(),
            feed.rights.as_deref(),
            feed.language.as_deref(),
            feed.id.as_deref(),
        ]
    }

    #[test]
    fn test_feed_fallbacks_fill_empty_values_but_do_not_overwrite() {
        let mut feed = FeedMeta {
            title: Some(String::new()),
            subtitle: Some(String::new()),
            publisher: Some("".into()),
            rights: Some(String::new()),
            language: Some("".into()),
            id: Some(String::new()),
            ..Default::default()
        };
        for value in ["first", "second"] {
            for element in [
                "title",
                "description",
                "publisher",
                "rights",
                "language",
                "identifier",
            ] {
                handle_feed_element(element, value, &mut feed, &ParserLimits::default());
            }
            assert_eq!(feed_fallbacks(&feed), [Some("first"); 6]);
        }
    }

    #[test]
    fn test_entry_fallbacks_fill_empty_values_but_do_not_overwrite() {
        let mut entry = Entry {
            title: Some(String::new()),
            summary: Some(String::new()),
            rights: Some(String::new()),
            id: Some("".into()),
            ..Default::default()
        };
        for value in ["first", "second"] {
            for element in ["title", "description", "rights", "identifier"] {
                handle_entry_element(element, value, &mut entry, &ParserLimits::default());
            }
            let values = [
                entry.title.as_deref(),
                entry.summary.as_deref(),
                entry.rights.as_deref(),
                entry.id.as_deref(),
            ];
            assert_eq!(values, [Some("first"); 4]);
        }
    }

    #[test]
    fn test_entry_dc_rights_sets_both_fields() {
        let mut entry = Entry::default();
        handle_entry_element(
            "rights",
            "Copyright 2024 Example",
            &mut entry,
            &ParserLimits::default(),
        );

        assert_eq!(entry.rights.as_deref(), Some("Copyright 2024 Example"));
        assert_eq!(entry.dc_rights.as_deref(), Some("Copyright 2024 Example"));
    }

    #[test]
    fn test_entry_dc_rights_does_not_overwrite_rights() {
        let mut entry = Entry {
            rights: Some("Atom rights".to_string()),
            ..Default::default()
        };
        handle_entry_element("rights", "DC rights", &mut entry, &ParserLimits::default());

        // dc:rights should not overwrite rights already set (e.g. by Atom <rights>)
        assert_eq!(entry.rights.as_deref(), Some("Atom rights"));
        assert_eq!(entry.dc_rights.as_deref(), Some("DC rights"));
    }
}
