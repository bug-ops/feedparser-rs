//! Acceptance tests for #802: an inner `xml:base` applies in every value whose type the feed
//! does not declare.

use feedparser_rs::{ParsedFeed, Result, parse};

const NS: &str = "xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\" \
    xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"";

/// `<p xml:base="http://inner.org/"><a href="p">x</a></p>` as escaped text.
const VALUE: &str =
    "&lt;p xml:base=\"http://inner.org/\"&gt;&lt;a href=\"p\"&gt;x&lt;/a&gt;&lt;/p&gt;";

const INNER: &str = "http://inner.org/p";
const OUTER: &str = "http://l.org/p";

fn channel(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rss version=\"2.0\" {NS}><channel><link>http://l.org/</link>{body}</channel></rss>"
        )
        .as_bytes(),
    )
}

fn item(body: &str) -> Result<ParsedFeed> {
    channel(&format!("<item>{body}</item>"))
}

fn assert_links_to(url: &str, value: Option<&str>, label: &str) {
    let value = value.unwrap_or_default();
    assert!(
        value.contains(&format!("href=\"{url}\"")),
        "{label}: {value:?}"
    );
}

#[test]
fn parse_applies_an_inner_base_in_an_item_itunes_summary() -> Result<()> {
    let feed = item(&format!("<itunes:summary>{VALUE}</itunes:summary>"))?;
    let entry = &feed.entries[0];
    let itunes = entry.itunes.as_ref().and_then(|i| i.summary.as_deref());
    assert_links_to(INNER, itunes, "itunes.summary");
    assert_links_to(INNER, entry.summary.as_deref(), "summary");
    Ok(())
}

#[test]
fn parse_applies_an_inner_base_in_a_feed_itunes_summary() -> Result<()> {
    let feed = channel(&format!("<itunes:summary>{VALUE}</itunes:summary>"))?;
    assert_links_to(INNER, feed.feed.summary.as_deref(), "feed.summary");
    Ok(())
}

#[test]
fn parse_applies_an_inner_base_in_dc_rights() -> Result<()> {
    let element = format!("<dc:rights>{VALUE}</dc:rights>");
    let feed = channel(&element)?;
    assert_links_to(INNER, feed.feed.dc_rights.as_deref(), "feed.dc_rights");
    let feed = item(&element)?;
    assert_links_to(
        INNER,
        feed.entries[0].dc_rights.as_deref(),
        "entry.dc_rights",
    );
    Ok(())
}

#[test]
fn parse_applies_an_inner_base_in_a_media_description_without_a_type() -> Result<()> {
    let feed = item(&format!("<media:description>{VALUE}</media:description>"))?;
    let entry = &feed.entries[0];
    assert_links_to(
        INNER,
        entry.media_description.as_deref(),
        "media_description",
    );
    assert_links_to(INNER, entry.summary.as_deref(), "summary");
    Ok(())
}

#[test]
fn parse_applies_an_inner_base_in_escaped_rss_text() -> Result<()> {
    let body = format!(
        "<title>{VALUE}</title><description>{VALUE}</description><copyright>{VALUE}</copyright>"
    );
    let meta = channel(&body)?.feed;
    assert_links_to(INNER, meta.title.as_deref(), "feed.title");
    assert_links_to(INNER, meta.subtitle.as_deref(), "feed.subtitle");
    assert_links_to(INNER, meta.rights.as_deref(), "feed.rights");
    let feed = item(&format!(
        "<title>{VALUE}</title><description>{VALUE}</description>"
    ))?;
    let entry = &feed.entries[0];
    assert_links_to(INNER, entry.title.as_deref(), "entry.title");
    assert_links_to(INNER, entry.summary.as_deref(), "entry.summary");
    let detail = entry.summary_detail.as_ref().map(|d| d.value.as_str());
    assert_links_to(INNER, detail, "entry.summary_detail");
    Ok(())
}

#[test]
fn parse_keeps_the_outer_base_in_content_encoded_and_typed_media_description() -> Result<()> {
    // Regression guard: a declared or fixed type is taken at its word.
    let feed = item(&format!("<content:encoded>{VALUE}</content:encoded>"))?;
    let content = feed.entries[0].content.first().map(|c| c.value.as_str());
    assert_links_to(OUTER, content, "content");
    let feed = item(&format!(
        "<media:description type=\"html\">{VALUE}</media:description>"
    ))?;
    assert_links_to(OUTER, feed.entries[0].summary.as_deref(), "summary");
    Ok(())
}

#[test]
fn parse_keeps_the_outer_base_in_an_atom_html_value() -> Result<()> {
    // Regression guard.
    let feed = parse(
        format!(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://l.org/\">\
             <entry><summary type=\"html\">{VALUE}</summary></entry></feed>"
        )
        .as_bytes(),
    )?;
    assert_links_to(OUTER, feed.entries[0].summary.as_deref(), "summary");
    Ok(())
}
