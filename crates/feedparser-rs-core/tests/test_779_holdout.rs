//! Holdout tests for #779.

use feedparser_rs::{Result, parse};

const NS: &str = "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\"";

const HTML: &str = "<![CDATA[<a href=\"p\">x</a>]]>";

fn rss(channel: &str) -> String {
    format!(
        "<rss version=\"2.0\" xml:base=\"http://root.org/\" {NS}><channel>{channel}</channel></rss>"
    )
}

fn assert_links(value: Option<&str>, url: &str) {
    let value = value.unwrap_or_default();
    assert!(
        value.contains(&format!("href=\"{url}\"")),
        "{value:?} lacks {url}"
    );
}

#[test]
fn parse_resolves_channel_itunes_text() -> Result<()> {
    let feed = parse(
        rss(&format!(
            "<itunes:subtitle xml:base=\"http://s.org/\">{HTML}</itunes:subtitle>\
             <itunes:summary>{HTML}</itunes:summary>"
        ))
        .as_bytes(),
    )?;
    let itunes = feed.feed.itunes.as_ref();
    assert_links(itunes.and_then(|i| i.subtitle.as_deref()), "http://s.org/p");
    assert_links(
        itunes.and_then(|i| i.summary.as_deref()),
        "http://root.org/p",
    );
    Ok(())
}

#[test]
fn parse_gives_a_promoted_title_the_base_of_its_element() -> Result<()> {
    let feed = parse(
        rss(&format!(
            "<item><dc:title xml:base=\"http://own.org/\">{HTML}</dc:title></item>"
        ))
        .as_bytes(),
    )?;
    assert_links(feed.entries[0].title.as_deref(), "http://own.org/p");
    Ok(())
}

#[test]
fn parse_resolves_media_group_children_against_the_group_base() -> Result<()> {
    let feed = parse(
        rss(&format!(
            "<item><media:group xml:base=\"http://group.org/\">\
             <media:description>{HTML}</media:description></media:group></item>"
        ))
        .as_bytes(),
    )?;
    assert_links(
        feed.entries[0].media_description.as_deref(),
        "http://group.org/p",
    );
    Ok(())
}

#[test]
fn parse_falls_back_to_the_source_base() -> Result<()> {
    let xml = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry>\
        <source xml:base=\"http://src.org/\">\
        <rights type=\"html\">&lt;a href=\"p\"&gt;x&lt;/a&gt;</rights></source></entry></feed>";
    let feed = parse(xml.as_bytes())?;
    let source = feed.entries[0].source.as_ref();
    assert_links(source.and_then(|s| s.rights.as_deref()), "http://src.org/p");
    Ok(())
}
