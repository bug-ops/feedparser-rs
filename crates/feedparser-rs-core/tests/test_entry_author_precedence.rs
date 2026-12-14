//! Tests for issue #172: entry.author precedence and raw string format.
//!
//! 1. of `<author>` and dc:creator, the last one wins (#698)
//! 2. <author> raw string must be preserved in entry.author (not parsed name)

use feedparser_rs::parse;

#[test]
fn test_dc_creator_overrides_author() {
    let xml = include_bytes!("../../../tests/fixtures/rss/entry_author_dc_creator.xml");
    let result = parse(xml).unwrap();
    let entry = &result.entries[0];

    // dc:creator wins over <author>
    assert_eq!(entry.author.as_deref(), Some("DC Creator"));
    // the last author element also provides author_detail
    let detail = entry
        .author_detail
        .as_ref()
        .expect("author_detail must be set");
    assert_eq!(detail.name.as_deref(), Some("DC Creator"));
    // the earlier <author> email does not leak into the detail that replaced it
    assert_eq!(detail.email.as_deref(), None);
    let emails: Vec<_> = entry
        .authors
        .iter()
        .filter_map(|a| a.email.as_deref())
        .collect();
    assert_eq!(emails, ["email@x.com"]);
    // dc_creator field
    assert_eq!(entry.dc_creator.as_deref(), Some("DC Creator"));
    // feed must not have bozo
    assert!(!result.bozo);
}

#[test]
fn test_author_wins_over_an_earlier_dc_creator() {
    // dc:creator appears before <author>
    let xml = include_bytes!("../../../tests/fixtures/rss/entry_author_dc_creator_first.xml");
    let result = parse(xml).unwrap();
    let entry = &result.entries[0];

    assert_eq!(entry.author.as_deref(), Some("email@x.com (Name)"));
    let detail = entry
        .author_detail
        .as_ref()
        .expect("author_detail must be set");
    assert_eq!(detail.name.as_deref(), Some("Name"));
    assert_eq!(detail.email.as_deref(), Some("email@x.com"));
    assert_eq!(entry.dc_creator.as_deref(), Some("DC Creator"));
    assert!(!result.bozo);
}

#[test]
fn test_author_raw_string_preserved() {
    let xml = include_bytes!("../../../tests/fixtures/rss/entry_author_raw.xml");
    let result = parse(xml).unwrap();
    let entry = &result.entries[0];

    // author flat field must be the raw string, not parsed name
    assert_eq!(entry.author.as_deref(), Some("email@x.com (Author Name)"));
    // author_detail must have parsed fields
    let detail = entry
        .author_detail
        .as_ref()
        .expect("author_detail must be set");
    assert_eq!(detail.name.as_deref(), Some("Author Name"));
    assert!(!result.bozo);
}
