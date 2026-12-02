//! Text processing utilities
//!
//! This module provides functions for text manipulation,
//! such as trimming, normalizing whitespace, and encoding conversion.

use crate::types::{Email, Person};

/// Efficient bytes to string conversion - zero-copy for valid UTF-8
///
/// Uses `std::str::from_utf8()` for zero-copy conversion when the input
/// is valid UTF-8, falling back to lossy conversion otherwise.
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::text::bytes_to_string;
///
/// let valid_utf8 = b"Hello, world!";
/// assert_eq!(bytes_to_string(valid_utf8), "Hello, world!");
///
/// let invalid_utf8 = &[0xFF, 0xFE, 0xFD];
/// let result = bytes_to_string(invalid_utf8);
/// assert!(!result.is_empty()); // Lossy conversion succeeded
/// ```
#[inline]
pub fn bytes_to_string(value: &[u8]) -> String {
    std::str::from_utf8(value).map_or_else(
        |_| String::from_utf8_lossy(value).into_owned(),
        std::string::ToString::to_string,
    )
}

/// Truncates a string to at most `max_len` bytes, cutting at a `char` boundary
///
/// Enforces the byte limits of [`crate::ParserLimits`] on copied values, so
/// multibyte text cannot exceed them. A character that does not fit entirely is
/// left out, so the result may be shorter than `max_len` bytes.
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::text::truncate_to_length;
///
/// assert_eq!(truncate_to_length("hello world", 5), "hello");
/// assert_eq!(truncate_to_length("hi", 100), "hi");
/// assert_eq!(truncate_to_length("ééé", 5), "éé");
/// ```
#[inline]
#[must_use]
#[expect(
    clippy::string_slice,
    reason = "`floor_char_boundary` always returns a char boundary"
)]
pub fn truncate_to_length(s: &str, max_len: usize) -> String {
    s[..s.floor_char_boundary(max_len)].to_owned()
}

/// Parses an RSS person string into a structured `Person`.
///
/// Recognizes common RSS author formats:
/// - `email (Name)` → `Person { name: Some("Name"), email: Some("email") }`
/// - `Name <email>` → `Person { name: Some("Name"), email: Some("email") }`
/// - bare email (contains `@`) → `Person { email: Some(text) }`
/// - plain string → `Person { name: Some(text) }`
///
/// # Examples
///
/// ```
/// use feedparser_rs::util::text::parse_rss_person;
///
/// let p = parse_rss_person("editor@example.com (John Editor)");
/// assert_eq!(p.name.as_deref(), Some("John Editor"));
/// assert_eq!(p.email.as_deref(), Some("editor@example.com"));
///
/// let p = parse_rss_person("John Editor <editor@example.com>");
/// assert_eq!(p.name.as_deref(), Some("John Editor"));
/// assert_eq!(p.email.as_deref(), Some("editor@example.com"));
///
/// let p = parse_rss_person("just-a-name");
/// assert_eq!(p.name.as_deref(), Some("just-a-name"));
/// assert!(p.email.is_none());
/// ```
#[must_use]
pub fn parse_rss_person(text: &str) -> Person {
    let text = text.trim();

    // Pattern: "email (Name)"
    if let Some(inner) = text.strip_suffix(')')
        && let Some((email_part, name_part)) = inner.split_once('(')
    {
        let email_part = email_part.trim();
        let name_part = name_part.trim();
        if !email_part.is_empty() {
            return Person {
                name: if name_part.is_empty() {
                    None
                } else {
                    Some(name_part.into())
                },
                email: Some(Email::new(email_part.to_string())),
                uri: None,
                avatar: None,
                ..Person::default()
            };
        }
    }

    // Pattern: "Name <email>"
    if let Some(inner) = text.strip_suffix('>')
        && let Some((name_part, email_part)) = inner.rsplit_once('<')
    {
        let name_part = name_part.trim();
        let email_part = email_part.trim();
        if !email_part.is_empty() {
            return Person {
                name: if name_part.is_empty() {
                    None
                } else {
                    Some(name_part.into())
                },
                email: Some(Email::new(email_part.to_string())),
                uri: None,
                avatar: None,
                ..Person::default()
            };
        }
    }

    // Bare email or plain name
    if text.contains('@') {
        Person {
            name: None,
            email: Some(Email::new(text.to_string())),
            uri: None,
            avatar: None,
            ..Person::default()
        }
    } else {
        Person::from_name(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rss_person_email_paren_name() {
        let p = parse_rss_person("editor@example.com (John Editor)");
        assert_eq!(p.name.as_deref(), Some("John Editor"));
        assert_eq!(p.email.as_deref(), Some("editor@example.com"));
    }

    #[test]
    fn test_parse_rss_person_name_angle_email() {
        let p = parse_rss_person("John Editor <editor@example.com>");
        assert_eq!(p.name.as_deref(), Some("John Editor"));
        assert_eq!(p.email.as_deref(), Some("editor@example.com"));
    }

    #[test]
    fn test_parse_rss_person_bare_email() {
        let p = parse_rss_person("editor@example.com");
        assert!(p.name.is_none());
        assert_eq!(p.email.as_deref(), Some("editor@example.com"));
    }

    #[test]
    fn test_parse_rss_person_plain_name() {
        let p = parse_rss_person("John Editor");
        assert_eq!(p.name.as_deref(), Some("John Editor"));
        assert!(p.email.is_none());
    }

    #[test]
    fn test_parse_rss_person_empty_name_in_parens() {
        let p = parse_rss_person("editor@example.com ()");
        assert!(p.name.is_none());
        assert_eq!(p.email.as_deref(), Some("editor@example.com"));
    }
}
