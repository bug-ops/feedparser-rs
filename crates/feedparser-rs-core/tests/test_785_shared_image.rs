//! Acceptance tests for #785: one image reader for RSS 2.0 and RSS 1.0, behaviour unchanged.

use feedparser_rs::{ParsedFeed, Result, parse};

const BODY: &str = "<url>i.png</url><title>T</title><link>home</link>\
    <width>10</width><height>20</height><description>D</description>";

fn rss2(channel: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rss version=\"2.0\" xml:base=\"http://e.org/b/\"><channel>{channel}</channel></rss>"
        )
        .as_bytes(),
    )
}

fn rss1(after_channel: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xml:base=\"http://e.org/b/\"><channel><title>c</title></channel>{after_channel}</rdf:RDF>"
        )
        .as_bytes(),
    )
}

fn fields(feed: &ParsedFeed) -> Option<(&str, Option<&str>, Option<&str>)> {
    let image = feed.feed.image.as_ref()?;
    Some((
        image.url.as_str(),
        image.title.as_deref(),
        image.link.as_deref(),
    ))
}

const COMMON: (&str, Option<&str>, Option<&str>) = (
    "http://e.org/b/i.png",
    Some("T"),
    Some("http://e.org/b/home"),
);

#[test]
fn parse_reads_every_rss2_image_field() -> Result<()> {
    let feed = rss2(&format!("<image>{BODY}</image>"))?;
    let image = feed.feed.image.as_ref();
    assert_eq!(fields(&feed), Some(COMMON));
    assert_eq!(
        image.map(|i| (i.width, i.height, i.description.as_deref())),
        Some((Some(10), Some(20), Some("D")))
    );
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn parse_reads_only_url_title_and_link_of_an_rss10_image() -> Result<()> {
    let feed = rss1(&format!(
        "<image>{BODY}</image><item><title>a</title></item>"
    ))?;
    let image = feed.feed.image.as_ref();
    assert_eq!(fields(&feed), Some(COMMON));
    assert_eq!(
        image.map(|i| (i.width, i.height, i.description.as_deref())),
        Some((None, None, None))
    );
    assert_eq!(feed.entries.len(), 1);
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn parse_skips_an_image_without_url_and_reads_on() -> Result<()> {
    let body = "<image><title>T</title><link>home</link></image><item><title>a</title></item>";
    for feed in [rss2(body)?, rss1(body)?] {
        assert!(feed.feed.image.is_none(), "{:?}", feed.version);
        assert_eq!(feed.entries.len(), 1, "{:?}", feed.version);
        assert!(!feed.bozo, "{:?}", feed.version);
    }
    Ok(())
}

#[test]
fn parse_handles_empty_rss10_image_elements() -> Result<()> {
    let feed = rss1(
        "<image><title/><url>i.png</url><link/><width/></image><item><title>a</title></item>",
    )?;
    assert_eq!(fields(&feed), Some(("http://e.org/b/i.png", None, None)));
    assert_eq!(feed.entries.len(), 1);
    assert!(!feed.bozo);
    Ok(())
}
