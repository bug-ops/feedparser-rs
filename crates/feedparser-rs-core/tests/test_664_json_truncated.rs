//! #664: a truncated or corrupted JSON Feed keeps the metadata and the complete leading items.

use feedparser_rs::{FeedVersion, ParserLimits, Result, parse, parse_with_limits};

const ITEMS: usize = 20;

fn document() -> String {
    let items: Vec<String> = (0..ITEMS)
        .map(|i| format!(r#"{{"id":"id-{i}","title":"Item {i}","content_text":"body {i}"}}"#))
        .collect();
    format!(
        r#"{{"version":"https://jsonfeed.org/version/1.1","title":"Feed","items":[{}]}}"#,
        items.join(",")
    )
}

#[test]
fn well_formed_feed_is_unchanged() -> Result<()> {
    let feed = parse(document().as_bytes())?;
    assert!(!feed.bozo);
    assert_eq!(feed.entries.len(), ITEMS);
    assert_eq!(feed.version, FeedVersion::JsonFeed11);
    Ok(())
}

#[test]
fn cut_at_half_and_ninety_percent_keeps_leading_items() -> Result<()> {
    let data = document();
    let mut previous = 0;
    for percent in [50, 90] {
        let cut = data.len() * percent / 100;
        let feed = parse(&data.as_bytes()[..cut])?;
        assert!(feed.bozo, "{percent}%");
        assert!(
            feed.bozo_exception
                .as_deref()
                .is_some_and(|m| m.contains("JSON parse error")),
            "{percent}%"
        );
        assert_eq!(feed.version, FeedVersion::JsonFeed11, "{percent}%");
        assert_eq!(feed.feed.title.as_deref(), Some("Feed"), "{percent}%");
        assert!(feed.entries.len() > previous, "{percent}%");
        assert!(feed.entries.len() < ITEMS, "{percent}%");
        for (i, entry) in feed.entries.iter().enumerate() {
            assert_eq!(entry.id.as_deref(), Some(format!("id-{i}").as_str()));
        }
        previous = feed.entries.len();
    }
    Ok(())
}

#[test]
fn control_character_inside_a_string_keeps_earlier_items() -> Result<()> {
    let data = document().replace("body 5", "bo\u{1}dy 5");
    let feed = parse(data.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("Feed"));
    assert_eq!(feed.entries.len(), 5);
    Ok(())
}

#[test]
fn trailing_garbage_keeps_everything_and_sets_bozo() -> Result<()> {
    let data = format!("{} x", document());
    let feed = parse(data.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), ITEMS);
    Ok(())
}

#[test]
fn max_entries_still_applies_on_the_partial_path() -> Result<()> {
    let data = document();
    let limits = ParserLimits::default().with_max_entries(3);
    let feed = parse_with_limits(&data.as_bytes()[..data.len() * 9 / 10], limits)?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 3);
    Ok(())
}
