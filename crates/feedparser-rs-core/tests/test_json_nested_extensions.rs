//! Caps on `_`-prefixed extension members of JSON Feed hubs and attachments (#623):
//! the per-scope count cap, the per-value size cap and the document memory budget.

use feedparser_rs::{Enclosure, Link, ParsedFeed, ParserLimits, Result, parse_with_limits};
use std::fmt::Write as _;

const JSON_11: &str = "https://jsonfeed.org/version/1.1";

fn parse_json(members: &str, limits: ParserLimits) -> Result<ParsedFeed> {
    let data = format!(r#"{{"version":"{JSON_11}",{members}}}"#);
    let feed = parse_with_limits(data.as_bytes(), limits)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(feed)
}

fn hubs(feed: &ParsedFeed) -> Vec<&Link> {
    feed.feed
        .links
        .iter()
        .filter(|link| link.rel.as_deref() == Some("hub"))
        .collect()
}

fn attachments(feed: &ParsedFeed) -> &[Enclosure] {
    &feed.entries[0].enclosures
}

fn one_item(attachments: &str) -> String {
    format!(r#""items":[{{"attachments":[{attachments}]}}]"#)
}

fn sorted_keys(extensions: &std::collections::HashMap<String, serde_json::Value>) -> Vec<&str> {
    let mut keys: Vec<_> = extensions.keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

#[test]
fn test_count_cap_applies_to_hub_and_attachment_scopes() -> Result<()> {
    let limits = ParserLimits::default().with_max_json_extensions(2);
    let members = r#""hubs":[{"url":"https://h","_d":1,"_c":2,"_b":3,"_a":4}],
        "items":[{"attachments":[{"url":"https://a","_d":1,"_c":2,"_b":3,"_a":4}]}]"#;
    let feed = parse_json(members, limits)?;

    assert_eq!(sorted_keys(&hubs(&feed)[0].json_extensions), ["_a", "_b"]);
    assert_eq!(
        sorted_keys(&attachments(&feed)[0].json_extensions),
        ["_a", "_b"]
    );
    Ok(())
}

#[test]
fn test_count_cap_is_per_object_not_per_array() -> Result<()> {
    let limits = ParserLimits::default().with_max_json_extensions(1);
    let two = r#"{"url":"https://a","_x":1},{"url":"https://b","_x":2}"#;
    let feed = parse_json(&one_item(two), limits)?;

    let kept: Vec<_> = attachments(&feed)
        .iter()
        .map(|attachment| attachment.json_extensions.len())
        .collect();
    assert_eq!(kept, [1, 1]);
    Ok(())
}

#[test]
fn test_value_size_cap_drops_only_the_oversized_extension() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(64);
    let big = "y".repeat(100);
    let members = format!(
        r#""hubs":[{{"url":"https://h","_big":"{big}","_small":1}}],
           {}"#,
        one_item(&format!(
            r#"{{"url":"https://a","_big":"{big}","_small":1}}"#
        ))
    );
    let feed = parse_json(&members, limits)?;

    assert_eq!(sorted_keys(&hubs(&feed)[0].json_extensions), ["_small"]);
    assert_eq!(
        sorted_keys(&attachments(&feed)[0].json_extensions),
        ["_small"]
    );
    Ok(())
}

#[test]
fn test_memory_cap_drops_extensions_without_bozo() -> Result<()> {
    let limits = ParserLimits::default().with_max_json_extension_memory_bytes(0);
    let members = format!(
        r#""hubs":[{{"url":"https://h","_x":1}}],{}"#,
        one_item(r#"{"url":"https://a","_x":1}"#)
    );
    let feed = parse_json(&members, limits)?;

    assert!(hubs(&feed)[0].json_extensions.is_empty());
    assert!(attachments(&feed)[0].json_extensions.is_empty());
    assert_eq!(hubs(&feed).len(), 1);
    assert_eq!(attachments(&feed).len(), 1);
    Ok(())
}

fn many_attachments(count: usize) -> String {
    let mut list = String::new();
    for i in 0..count {
        if i > 0 {
            list.push(',');
        }
        let _ = write!(list, r#"{{"url":"https://a/{i}","_x":{i}}}"#);
    }
    one_item(&list)
}

fn extensions_kept(feed: &ParsedFeed) -> usize {
    attachments(feed)
        .iter()
        .filter(|attachment| !attachment.json_extensions.is_empty())
        .count()
}

#[test]
fn test_document_budget_is_shared_by_all_attachment_scopes() -> Result<()> {
    const COUNT: usize = 20;
    let members = many_attachments(COUNT);

    let unbounded = parse_json(&members, ParserLimits::default())?;
    assert_eq!(extensions_kept(&unbounded), COUNT);

    let limited = ParserLimits::default().with_max_json_extension_memory_bytes(2048);
    let bounded = parse_json(&members, limited)?;
    let kept = extensions_kept(&bounded);
    assert!(0 < kept && kept < COUNT, "{kept}");
    assert_eq!(attachments(&bounded).len(), COUNT);

    // Admitted in document order: the first ones survive.
    let flags: Vec<_> = attachments(&bounded)
        .iter()
        .map(|attachment| !attachment.json_extensions.is_empty())
        .collect();
    assert!(flags[..kept].iter().all(|kept| *kept), "{flags:?}");
    Ok(())
}

#[test]
fn test_budget_is_shared_between_feed_and_nested_scopes() -> Result<()> {
    let members = format!(r#""_root":"{}",{}"#, "r".repeat(1500), many_attachments(5));
    let limits = ParserLimits::default().with_max_json_extension_memory_bytes(2048);
    let feed = parse_json(&members, limits)?;

    assert_eq!(feed.feed.json_extensions.len(), 1);
    assert!(extensions_kept(&feed) < 5);
    Ok(())
}

#[test]
fn test_inherited_feed_authors_do_not_copy_extensions() -> Result<()> {
    let items = vec!["{}"; 50].join(",");
    let members = format!(
        r#""authors":[{{"name":"a","_x":"{}"}}],"items":[{items}]"#,
        "z".repeat(10_000)
    );
    let feed = parse_json(&members, ParserLimits::default())?;

    assert_eq!(feed.feed.authors[0].json_extensions.len(), 1);
    for entry in &feed.entries {
        assert_eq!(entry.authors.len(), 1);
        assert!(entry.authors[0].json_extensions.is_empty());
        assert!(
            entry
                .author_detail
                .as_ref()
                .is_some_and(|detail| detail.json_extensions.is_empty())
        );
    }
    Ok(())
}
