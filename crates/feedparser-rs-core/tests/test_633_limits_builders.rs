//! #633: `with_*` builders on `ParserLimits` and `ParseOptions`.
//! Fails to compile until the builders exist.

use feedparser_rs::{ParseOptions, ParserLimits};

macro_rules! assert_builder {
    ($($field:ident => $setter:ident),+ $(,)?) => {
        $(
            {
                let default = ParserLimits::default();
                let changed = default.$setter(default.$field.wrapping_add(1));
                assert_eq!(changed.$field, default.$field.wrapping_add(1), stringify!($setter));
                let mut restored = changed;
                restored.$field = default.$field;
                assert_eq!(restored, default, "{} touched another field", stringify!($setter));
            }
        )+
    };
}

#[test]
fn every_limit_field_has_a_builder_that_sets_only_that_field() {
    assert_builder! {
        max_entries => with_max_entries,
        max_links_per_feed => with_max_links_per_feed,
        max_links_per_entry => with_max_links_per_entry,
        max_authors => with_max_authors,
        max_contributors => with_max_contributors,
        max_tags => with_max_tags,
        max_content_blocks => with_max_content_blocks,
        max_enclosures => with_max_enclosures,
        max_namespaces => with_max_namespaces,
        max_nesting_depth => with_max_nesting_depth,
        max_html_nesting_depth => with_max_html_nesting_depth,
        max_text_length => with_max_text_length,
        max_feed_size_bytes => with_max_feed_size_bytes,
        max_attribute_length => with_max_attribute_length,
        max_podcast_soundbites => with_max_podcast_soundbites,
        max_podcast_transcripts => with_max_podcast_transcripts,
        max_podcast_funding => with_max_podcast_funding,
        max_podcast_persons => with_max_podcast_persons,
        max_value_recipients => with_max_value_recipients,
        max_podcast_alternate_enclosures => with_max_podcast_alternate_enclosures,
        max_podcast_alternate_enclosure_sources => with_max_podcast_alternate_enclosure_sources,
        max_podcast_podroll => with_max_podcast_podroll,
        max_podcast_social_interact => with_max_podcast_social_interact,
        max_podcast_txt => with_max_podcast_txt,
        max_podcast_follow => with_max_podcast_follow,
        max_podcast_chat => with_max_podcast_chat,
        max_podcast_value_time_splits => with_max_podcast_value_time_splits,
        max_json_extensions => with_max_json_extensions,
        max_json_extension_memory_bytes => with_max_json_extension_memory_bytes,
    }
}

#[test]
fn builders_chain() {
    let limits = ParserLimits::strict()
        .with_max_entries(3)
        .with_max_text_length(64);
    assert_eq!(limits.max_entries, 3);
    assert_eq!(limits.max_text_length, 64);
    assert_eq!(
        limits.max_tags,
        ParserLimits::strict().max_tags,
        "unrelated field keeps the preset value"
    );
}

#[test]
fn parse_options_builders_set_their_field_only() {
    let options = ParseOptions::default()
        .with_limits(ParserLimits::strict())
        .with_sanitize_html(false)
        .with_resolve_relative_uris(false);
    assert_eq!(options.limits, ParserLimits::strict());
    assert!(!options.sanitize_html);
    assert!(!options.resolve_relative_uris);

    let untouched = ParseOptions::default().with_sanitize_html(false);
    assert!(untouched.resolve_relative_uris);
    assert_eq!(untouched.limits, ParserLimits::default());
}
