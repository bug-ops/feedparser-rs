//! Acceptance tests for #739: text that only looks like markup is escaped, not stripped.

use feedparser_rs::util::sanitize::{decode_entities, sanitize_feed};
use feedparser_rs::{
    ParseOptions, ParsedFeed, ParserLimits, Result, TextType, parse, parse_with_options,
};
use proptest::prelude::*;

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rss(title: &str, description: &str) -> String {
    format!(
        "<rss version=\"2.0\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><channel>\
         <item><title>{0}</title><description>{1}</description><dc:rights>{0}</dc:rights></item>\
         </channel></rss>",
        escape(title),
        escape(description)
    )
}

fn parse_item(value: &str, sanitize: bool) -> Result<ParsedFeed> {
    let options = ParseOptions::default().with_sanitize_html(sanitize);
    parse_with_options(rss(value, value).as_bytes(), &options)
}

/// The issue's four lookalike shapes plus the unclosed `</3` and `<?`.
const LOOKALIKES: [&str; 11] = [
    "if x<y then z=1",
    "Vec<Title> guide",
    "the <svg> element",
    "a <script> tag",
    "a <style> tag",
    "Map<K-V>",
    "x<input",
    "x<title",
    "i </3 this",
    "why <? not",
    "Vec<Title> & friends",
];

#[test]
fn parse_escapes_lookalike_in_rss_title_and_summary() -> Result<()> {
    for value in LOOKALIKES {
        let feed = parse_item(value, true)?;
        let entry = &feed.entries[0];
        let expected = escape(value);
        assert!(!feed.bozo, "{value}");
        assert_eq!(entry.title.as_deref(), Some(expected.as_str()), "{value}");
        assert_eq!(entry.summary.as_deref(), Some(expected.as_str()), "{value}");
        let detail = entry.title_detail.as_ref();
        assert_eq!(
            detail.map(|d| (d.content_type, d.value.as_str())),
            Some((TextType::Html, expected.as_str())),
            "{value}"
        );
    }
    Ok(())
}

#[test]
fn parse_escapes_lookalike_in_untyped_field() -> Result<()> {
    for value in LOOKALIKES {
        let feed = parse_item(value, true)?;
        assert_eq!(
            feed.entries[0].dc_rights.as_deref(),
            Some(escape(value).as_str()),
            "{value}"
        );
    }
    Ok(())
}

#[test]
fn parse_keeps_lookalike_verbatim_without_sanitizing() -> Result<()> {
    for value in LOOKALIKES {
        let feed = parse_item(value, false)?;
        let entry = &feed.entries[0];
        assert_eq!(entry.title.as_deref(), Some(value), "{value}");
        assert_eq!(entry.summary.as_deref(), Some(value), "{value}");
        assert_eq!(entry.dc_rights.as_deref(), Some(value), "{value}");
    }
    Ok(())
}

#[test]
fn parse_escapes_lookalike_in_rss10_title() -> Result<()> {
    let xml = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
               xmlns=\"http://purl.org/rss/1.0/\"><channel><title>t</title></channel>\
               <item><title>Vec&lt;Title&gt; guide</title></item></rdf:RDF>";
    let feed = parse(xml.as_bytes())?;
    assert_eq!(
        feed.entries[0].title.as_deref(),
        Some("Vec&lt;Title&gt; guide")
    );
    Ok(())
}

#[test]
fn parse_still_strips_lookalike_in_atom_html_title() -> Result<()> {
    let xml = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry>\
               <title type=\"html\">Vec&lt;Title&gt; guide</title></entry></feed>";
    let feed = parse(xml.as_bytes())?;
    assert_eq!(feed.entries[0].title.as_deref(), Some("Vec guide"));
    Ok(())
}

#[test]
fn sanitize_feed_leaves_an_escaped_lookalike_alone() -> Result<()> {
    let mut feed = parse_item("Vec<Title> guide", true)?;
    sanitize_feed(&mut feed, &ParserLimits::default());
    assert_eq!(
        feed.entries[0].title.as_deref(),
        Some("Vec&lt;Title&gt; guide")
    );
    Ok(())
}

#[test]
fn parse_sanitizes_truncated_allowed_tag() -> Result<()> {
    let feed = parse_item("pic <img src=\"x", true)?;
    assert_eq!(feed.entries[0].title.as_deref(), Some("pic "));
    assert_eq!(feed.entries[0].summary.as_deref(), Some("pic "));
    Ok(())
}

// Critic round 2, M1: a value cut inside an embed must not show markup as text.
#[test]
fn parse_does_not_show_a_truncated_embed_as_text() -> Result<()> {
    for tag in ["iframe", "script", "video", "object", "embed"] {
        let feed = parse_item(&format!("text <{tag} src=\"http://x"), true)?;
        let entry = &feed.entries[0];
        for value in [&entry.title, &entry.summary, &entry.dc_rights] {
            assert_eq!(value.as_deref(), Some("text "), "{tag}");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// An escaped lookalike decodes to the input and holds no tag.
    #[test]
    fn parse_escaped_lookalike_round_trips(
        head in "[a-z]{1,8}",
        name in "(Title|svg|style|script|K-V|my-element)",
        tail in "[a-z]{1,8}",
    ) {
        let value = format!("{head}<{name}> {tail}");
        let feed = parse_item(&value, true).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let title = feed.entries[0].title.clone().unwrap_or_default();
        prop_assert!(!title.contains('<'), "{}", title);
        prop_assert_eq!(decode_entities(&title), value);
    }
}
