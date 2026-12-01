//! Python feedparser backward compatibility field mappings.
//!
//! This module provides field alias mappings for deprecated Python feedparser field names.
//! Old field names map to new field names for backward compatibility.
//!
//! Example: `feed.description` → `feed.subtitle`
//!          `entry.guid` → `entry.id`

use std::collections::HashMap;
use std::sync::LazyLock;

use super::keys::{EntryKey, FeedKey};

/// Targets of a deprecated feed-level name, in the order they are tried.
pub fn feed_alias(name: &str) -> Option<&'static [FeedKey]> {
    use FeedKey as K;
    let targets: &[K] = match name {
        "description" => &[K::Subtitle, K::Summary],
        "description_detail" => &[K::SubtitleDetail, K::SummaryDetail],
        // `tagline` is the Atom 0.3 name, `info` the RSS 1.0 one.
        "tagline" | "info" => &[K::Subtitle],
        "tagline_detail" | "info_detail" => &[K::SubtitleDetail],
        "copyright" => &[K::Rights],
        "copyright_detail" => &[K::RightsDetail],
        "modified" => &[K::Updated],
        "modified_parsed" => &[K::UpdatedParsed],
        "date" => &[K::Updated, K::Published],
        "date_parsed" => &[K::UpdatedParsed, K::PublishedParsed],
        "url" => &[K::Link],
        _ => return None,
    };
    Some(targets)
}

/// Targets of a deprecated entry-level name, in the order they are tried.
pub fn entry_alias(name: &str) -> Option<&'static [EntryKey]> {
    use EntryKey as K;
    let targets: &[K] = match name {
        "guid" => &[K::Id],
        "description" => &[K::Summary],
        "description_detail" => &[K::SummaryDetail],
        "issued" => &[K::Published],
        "issued_parsed" => &[K::PublishedParsed],
        "modified" => &[K::Updated],
        "modified_parsed" => &[K::UpdatedParsed],
        "date" => &[K::Updated, K::Published],
        "date_parsed" => &[K::UpdatedParsed, K::PublishedParsed],
        _ => return None,
    };
    Some(targets)
}

/// Container-level field mappings for `PyParsedFeed`.
pub static CONTAINER_FIELD_MAP: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        let mut map = HashMap::new();

        // RSS uses <channel>, Atom uses <feed>
        map.insert("channel", "feed");

        // RSS uses <item>, Atom uses <entry>
        map.insert("items", "entries");

        map
    });

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feed_alias_targets_in_fallback_order() {
        assert_eq!(
            feed_alias("description"),
            Some([FeedKey::Subtitle, FeedKey::Summary].as_slice())
        );
        assert_eq!(feed_alias("modified"), Some([FeedKey::Updated].as_slice()));
        assert_eq!(feed_alias("guid"), None);
    }

    #[test]
    fn test_entry_alias_targets() {
        assert_eq!(entry_alias("guid"), Some([EntryKey::Id].as_slice()));
        assert_eq!(
            entry_alias("issued"),
            Some([EntryKey::Published].as_slice())
        );
        assert_eq!(entry_alias("url"), None);
    }

    #[test]
    fn test_container_field_map_channel() {
        assert_eq!(CONTAINER_FIELD_MAP.get("channel"), Some(&"feed"));
    }
}
