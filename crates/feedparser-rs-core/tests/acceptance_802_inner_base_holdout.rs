//! Holdout tests for #802.

use feedparser_rs::util::sanitize::sanitize_feed;
use feedparser_rs::{ParseOptions, ParserLimits, Result, parse, parse_with_options};

const XML: &str = "<rss version=\"2.0\" \
    xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\"><channel>\
    <link>http://l.org/</link><item><itunes:summary><![CDATA[\
    <div xml:base=\"http://inner.org/dir/\"><img src=\"i.png\"></div><a href=\"o\">o</a>\
    ]]></itunes:summary></item></channel></rss>";

#[test]
fn parse_scopes_an_inner_base_to_its_element_in_a_cdata_summary() -> Result<()> {
    let feed = parse(XML.as_bytes())?;
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(
        summary.contains("src=\"http://inner.org/dir/i.png\""),
        "{summary}"
    );
    assert!(summary.contains("href=\"http://l.org/o\""), "{summary}");
    Ok(())
}

#[test]
fn sanitize_feed_leaves_urls_under_an_inner_base_as_written() -> Result<()> {
    // Regression guard.
    let options = ParseOptions::default().with_sanitize_html(false);
    let mut feed = parse_with_options(XML.as_bytes(), &options)?;
    sanitize_feed(&mut feed, &ParserLimits::default());
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(summary.contains("src=\"i.png\""), "{summary}");
    Ok(())
}
