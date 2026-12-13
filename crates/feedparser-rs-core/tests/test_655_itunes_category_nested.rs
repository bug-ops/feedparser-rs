//! #655, #656, #657: nested and textless `itunes:category`, and `itunes:image` precedence.

use feedparser_rs::{ParserLimits, Result, parse, parse_with_limits};
use std::assert_matches;

const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd""#;

fn both_formats(body: &str) -> [String; 2] {
    [
        format!(r#"<rss version="2.0" {NS}><channel><title>t</title>{body}</channel></rss>"#),
        format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}><title>t</title>{body}</feed>"#),
    ]
}

fn terms(data: &str, limits: ParserLimits) -> Result<Vec<String>> {
    let feed = parse_with_limits(data.as_bytes(), limits)?;
    Ok(feed.feed.tags.iter().map(|t| t.term.to_string()).collect())
}

#[test]
fn test_all_nested_subcategories_become_tags() -> Result<()> {
    let body = r#"<itunes:category text="Arts"><itunes:category text="Books"/><itunes:category text="Design"/></itunes:category>"#;
    for data in both_formats(body) {
        assert_eq!(
            terms(&data, ParserLimits::default())?,
            ["Arts", "Books", "Design"],
            "{data}"
        );
        let feed = parse(data.as_bytes())?;
        let categories = feed.feed.itunes.map_or_default(|i| i.categories);
        assert_eq!(categories.len(), 1, "{data}");
        assert_eq!(categories[0].text, "Arts");
        assert_eq!(categories[0].subcategory.as_deref(), Some("Books"));
    }
    Ok(())
}

#[test]
fn test_nested_subcategories_respect_max_tags() -> Result<()> {
    let body = r#"<itunes:category text="Arts"><itunes:category text="B"/><itunes:category text="C"/><itunes:category text="D"/></itunes:category>"#;
    let limits = ParserLimits::default().with_max_tags(3);
    for data in both_formats(body) {
        assert_eq!(terms(&data, limits)?, ["Arts", "B", "C"], "{data}");
    }
    Ok(())
}

#[test]
fn test_textless_category_keeps_children_as_top_level() -> Result<()> {
    let body = r#"<itunes:category><itunes:category text="Sub"/></itunes:category><itunes:category text="After"/>"#;
    for data in both_formats(body) {
        assert_eq!(
            terms(&data, ParserLimits::default())?,
            ["Sub", "After"],
            "{data}"
        );
        let feed = parse(data.as_bytes())?;
        assert!(!feed.bozo, "{data}");
        let categories = feed.feed.itunes.map_or_default(|i| i.categories);
        let texts: Vec<_> = categories.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Sub", "After"], "{data}");
    }
    Ok(())
}

#[test]
fn test_textless_category_nested_two_levels() -> Result<()> {
    let body = r#"<itunes:category><itunes:category text="Sub"><itunes:category text="Leaf"/></itunes:category></itunes:category>"#;
    for data in both_formats(body) {
        assert_eq!(
            terms(&data, ParserLimits::default())?,
            ["Sub", "Leaf"],
            "{data}"
        );
    }
    Ok(())
}

#[test]
fn test_itunes_image_wins_over_rss_image_in_any_order() -> Result<()> {
    let itunes = r#"<itunes:image href="http://e/it.png"/>"#;
    let rss = r"<image><url>http://e/rss.png</url><title>RT</title><link>http://e/</link></image>";
    for body in [format!("{itunes}{rss}"), format!("{rss}{itunes}")] {
        let data =
            format!(r#"<rss version="2.0" {NS}><channel><title>t</title>{body}</channel></rss>"#);
        let feed = parse(data.as_bytes())?;
        let image = feed.feed.image;
        assert_eq!(
            image.as_ref().map(|i| i.url.as_str()),
            Some("http://e/it.png")
        );
        assert_eq!(image.and_then(|i| i.title), None);
    }
    Ok(())
}

#[test]
fn test_textless_chain_over_depth_limit_sets_bozo_and_resyncs() -> Result<()> {
    let body = r#"<itunes:category><itunes:category><itunes:category><itunes:category text="Deep"/></itunes:category></itunes:category></itunes:category><itunes:category text="After"/>"#;
    let limits = ParserLimits::default().with_max_nesting_depth(3);
    for data in both_formats(body) {
        let feed = parse_with_limits(data.as_bytes(), limits)?;
        assert!(feed.bozo, "{data}");
        let tags: Vec<_> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(tags, ["After"], "{data}");
    }
    Ok(())
}

/// A stack overflow aborts the whole test process, so a pass means the parse stayed shallow.
#[test]
fn test_deep_textless_category_chain_does_not_overflow_the_stack() {
    const LEVELS: usize = 30_000;
    let body = format!(
        "{}{}{}",
        "<itunes:category>".repeat(LEVELS),
        r#"<itunes:category text="Leaf"/>"#,
        "</itunes:category>".repeat(LEVELS)
    );
    let limits = ParserLimits::default().with_max_nesting_depth(LEVELS * 2);
    for data in both_formats(&body) {
        let parsed = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(move || terms(&data, limits).map(|t| t.iter().any(|term| term == "Leaf")))
            .map(std::thread::JoinHandle::join);
        assert_matches!(parsed, Ok(Ok(Ok(true))));
    }
}
