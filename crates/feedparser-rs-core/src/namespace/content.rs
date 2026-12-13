/// Content Module for RSS 1.0
///
/// Namespace: <http://purl.org/rss/1.0/modules/content/>
/// Prefix: content
///
/// This module provides parsing support for the Content namespace,
/// commonly used in `WordPress` and other RSS feeds to provide full
/// HTML content separate from the summary.
///
/// Elements:
/// - `content:encoded` → adds to entry.content with type "text/html", or
///   "application/xhtml+xml" when it holds child elements
use crate::{
    ParserLimits,
    parser::Prose,
    types::{Content, Entry, LimitedCollectionExt},
};

/// Content namespace URI
pub const CONTENT_NAMESPACE: &str = "http://purl.org/rss/1.0/modules/content/";

/// Handle Content namespace element at entry level
///
/// # Arguments
///
/// * `element` - Local name of the element (without namespace prefix)
/// * `text` - Text content of the element
/// * `entry` - Entry to update
/// * `lang` - Effective `xml:lang` of the content, if any
/// * `base` - Effective `xml:base` of the content, if any
/// * `limits` - `max_content_blocks` caps `entry.content`; extra blocks are dropped silently
pub fn handle_entry_element(
    element: &str,
    text: &str,
    entry: &mut Entry,
    lang: Option<&str>,
    base: Option<&str>,
    limits: &ParserLimits,
) {
    let text = Prose::Text(text.to_owned());
    handle_entry_prose(element, text, entry, lang, base, limits);
}

/// [`handle_entry_element`] for a value that may hold child markup.
pub(crate) fn handle_entry_prose(
    element: &str,
    text: Prose,
    entry: &mut Entry,
    lang: Option<&str>,
    base: Option<&str>,
    limits: &ParserLimits,
) {
    if element == "encoded" {
        // content:encoded → add to entry.content as HTML, or as xhtml when it holds markup
        let (value, content_type) = match text {
            Prose::Text(value) => (value, "text/html"),
            Prose::Markup(value) => (value, "application/xhtml+xml"),
        };
        entry.content.try_push_limited(
            Content {
                value,
                content_type: Some(content_type.into()),
                language: lang.filter(|s| !s.is_empty()).map(Into::into),
                base: base.filter(|s| !s.is_empty()).map(ToString::to_string),
                src: None,
            },
            limits.max_content_blocks,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_content_encoded() {
        let mut entry = Entry::default();
        let html = r"<p>Full HTML content with <strong>formatting</strong>.</p>";

        handle_entry_element(
            "encoded",
            html,
            &mut entry,
            None,
            None,
            &ParserLimits::default(),
        );

        assert_eq!(entry.content.len(), 1);
        assert_eq!(entry.content[0].value, html);
        assert_eq!(entry.content[0].content_type.as_deref(), Some("text/html"));
    }

    #[test]
    fn test_multiple_content_encoded() {
        let mut entry = Entry::default();

        handle_entry_element(
            "encoded",
            "<p>First content</p>",
            &mut entry,
            None,
            None,
            &ParserLimits::default(),
        );
        handle_entry_element(
            "encoded",
            "<p>Second content</p>",
            &mut entry,
            None,
            None,
            &ParserLimits::default(),
        );

        assert_eq!(entry.content.len(), 2);
    }

    #[test]
    fn test_content_with_cdata() {
        let mut entry = Entry::default();
        // CDATA markers are typically stripped by XML parser before we see it
        let html = r"<p>Content from <![CDATA[...]]></p>";

        handle_entry_element(
            "encoded",
            html,
            &mut entry,
            None,
            None,
            &ParserLimits::default(),
        );

        assert!(!entry.content.is_empty());
    }

    #[test]
    fn test_ignore_unknown_elements() {
        let mut entry = Entry::default();

        handle_entry_element(
            "unknown",
            "test",
            &mut entry,
            None,
            None,
            &ParserLimits::default(),
        );

        assert!(entry.content.is_empty());
    }

    #[test]
    fn test_content_encoded_with_lang_and_base() {
        let mut entry = Entry::default();
        let html = "<p>Content</p>";

        handle_entry_element(
            "encoded",
            html,
            &mut entry,
            Some("en"),
            Some("http://example.com/"),
            &ParserLimits::default(),
        );

        assert_eq!(entry.content.len(), 1);
        assert_eq!(entry.content[0].language.as_deref(), Some("en"));
        assert_eq!(
            entry.content[0].base.as_deref(),
            Some("http://example.com/")
        );
    }

    #[test]
    fn test_content_encoded_empty_lang_treated_as_none() {
        let mut entry = Entry::default();

        handle_entry_element(
            "encoded",
            "<p>Test</p>",
            &mut entry,
            Some(""),
            None,
            &ParserLimits::default(),
        );

        assert_eq!(entry.content.len(), 1);
        assert!(entry.content[0].language.is_none());
    }
}
