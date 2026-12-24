//! Acceptance tests for #778: lookalike text in guessed-type fields and in brackets holding `=`.

#[path = "common/linear.rs"]
mod linear;

use std::time::Duration;

use feedparser_rs::util::sanitize::sanitize_feed;
use feedparser_rs::{
    ParseOptions, ParsedFeed, ParserLimits, Result, TextType, parse, parse_with_options,
};
use proptest::prelude::*;

const NS: &str = "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\" \
    xmlns:atom=\"http://www.w3.org/2005/Atom\"";

const VALUE: &str = "Vec<Title> guide";
const ESCAPED: &str = "Vec&lt;Title&gt; guide";

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn atom(entry: &str) -> String {
    format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><entry>{entry}</entry></feed>")
}

fn rss(item: &str) -> String {
    format!("<rss version=\"2.0\" {NS}><channel><item>{item}</item></channel></rss>")
}

fn raw() -> ParseOptions {
    ParseOptions::default().with_sanitize_html(false)
}

fn title_of(xml: &str) -> Result<Option<String>> {
    Ok(parse(xml.as_bytes())?.entries[0].title.clone())
}

fn summary(feed: &ParsedFeed) -> Option<&str> {
    feed.entries[0].summary.as_deref()
}

#[test]
fn parse_escapes_lookalike_in_atom_fallback_summary() -> Result<()> {
    for tag in ["itunes:summary", "dc:description", "media:description"] {
        let feed = parse(atom(&format!("<{tag}>{}</{tag}>", escape(VALUE))).as_bytes())?;
        assert_eq!(summary(&feed), Some(ESCAPED), "{tag}");
        let kind = feed.entries[0]
            .summary_detail
            .as_ref()
            .map(|d| d.content_type);
        assert_eq!(kind, Some(TextType::Html), "{tag}");
        assert!(!feed.bozo, "{tag}");
    }
    Ok(())
}

#[test]
fn parse_escapes_lookalike_in_atom_fallback_title() -> Result<()> {
    for tag in ["dc:title", "itunes:title", "media:title"] {
        let title = title_of(&atom(&format!("<{tag}>{}</{tag}>", escape(VALUE))))?;
        assert_eq!(title.as_deref(), Some(ESCAPED), "{tag}");
    }
    Ok(())
}

#[test]
fn parse_strips_tag_in_atom_title_with_declared_html_type() -> Result<()> {
    let value = escape(VALUE);
    for xml in [
        atom(&format!("<title type=\"html\">{value}</title>")),
        rss(&format!("<atom:title type=\"html\">{value}</atom:title>")),
    ] {
        assert_eq!(title_of(&xml)?.as_deref(), Some("Vec guide"), "{xml}");
    }
    Ok(())
}

#[test]
fn parse_strips_tag_in_media_title_with_declared_html_type() -> Result<()> {
    let element = format!("<media:title type=\"html\">{}</media:title>", escape(VALUE));
    for xml in [atom(&element), rss(&element)] {
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.entries[0].title.as_deref(), Some("Vec guide"), "{xml}");
    }
    Ok(())
}

#[test]
fn parse_keeps_text_of_closed_bracket_holding_equals() -> Result<()> {
    for value in [
        "if x<y and z=1 -> go",
        "if n<p and q=1 -> go",
        "if pos<base and n=1 -> go",
        "Map<K=V>",
    ] {
        let feed = parse(rss(&format!("<title>{}</title>", escape(value))).as_bytes())?;
        assert_eq!(
            feed.entries[0].title.as_deref(),
            Some(escape(value).as_str()),
            "{value}"
        );
        assert!(!feed.bozo, "{value}");
    }
    Ok(())
}

#[test]
fn parse_shows_tag_with_spaced_equals_and_unquoted_value_as_text() -> Result<()> {
    for value in ["<img border src=x.png>", "<font size = 3>"] {
        let title = title_of(&rss(&format!("<title>{}</title>", escape(value))))?;
        assert_eq!(title.as_deref(), Some(escape(value).as_str()), "{value}");
    }
    Ok(())
}

#[test]
fn parse_sanitizes_tag_with_attributes_and_equals() -> Result<()> {
    for (value, expected) in [
        ("a <span onclick=\"x()\">b</span>", "a <span>b</span>"),
        ("a <font size=3>b</font>", "a b"),
    ] {
        let title = title_of(&rss(&format!("<title>{}</title>", escape(value))))?;
        assert_eq!(title.as_deref(), Some(expected), "{value}");
    }
    let value = escape("a <int N=3> b");
    let title = title_of(&rss(&format!("<title>{value}</title>")))?.unwrap_or_default();
    assert!(!title.contains("int"), "{title:?}");
    Ok(())
}

#[test]
fn parse_keeps_atom_fallback_verbatim_without_sanitizing() -> Result<()> {
    let xml = atom(&format!(
        "<itunes:summary>{}</itunes:summary>",
        escape(VALUE)
    ));
    let feed = parse_with_options(xml.as_bytes(), &raw())?;
    assert_eq!(summary(&feed), Some(VALUE));
    Ok(())
}

#[test]
fn sanitize_feed_after_parsing_keeps_atom_fallback_lookalike() -> Result<()> {
    let xml = atom(&format!(
        "<itunes:summary>{}</itunes:summary>",
        escape(VALUE)
    ));
    let mut feed = parse_with_options(xml.as_bytes(), &raw())?;
    sanitize_feed(&mut feed, &ParserLimits::default());
    assert_eq!(summary(&feed), Some(ESCAPED));
    Ok(())
}

#[cfg(feature = "serde")]
#[test]
fn sanitize_feed_after_serde_roundtrip_keeps_atom_fallback_lookalike()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let xml = atom(&format!(
        "<itunes:summary>{}</itunes:summary>",
        escape(VALUE)
    ));
    let feed = parse_with_options(xml.as_bytes(), &raw())?;
    let mut restored: ParsedFeed = serde_json::from_str(&serde_json::to_string(&feed)?)?;
    sanitize_feed(&mut restored, &ParserLimits::default());
    assert_eq!(summary(&restored), Some(ESCAPED));
    Ok(())
}

proptest! {
    /// A closed opener holding `=` is never left raw.
    #[test]
    fn parse_never_leaves_closed_opener_with_equals_raw(
        name in "zz[a-z]{0,6}",
        rest in "[ a-z0-9=\"'/:_-]{0,12}",
        value in "[a-z0-9\"']{0,6}",
    ) {
        let text = format!("x <{name} {rest}={value}> y");
        let title = title_of(&rss(&format!("<title>{}</title>", escape(&text))))
            .map_err(|e| TestCaseError::fail(e.to_string()))?
            .unwrap_or_default();
        prop_assert!(!title.contains("<zz"), "{text:?} -> {title:?}");
    }
}

#[test]
fn parse_is_linear_in_repeated_openers_before_an_equals() {
    fn run(xml: &str) {
        assert!(parse(xml.as_bytes()).is_ok());
    }
    let growth = linear::Growth {
        scale: 8,
        max_ratio: 24,
        noise_floor: Duration::from_millis(50),
    };
    let build = |n: usize| {
        let value = format!("{}{}=1>", "<a".repeat(n), " b".repeat(n));
        rss(&format!("<title>{}</title>", escape(&value)))
    };
    linear::assert_linear(&growth, build, 2_000, run);
}
