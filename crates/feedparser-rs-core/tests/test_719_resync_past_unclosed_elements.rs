//! #719: elements that are never closed do not hide the feed root behind them.

use feedparser_rs::{FeedVersion, Result, detect_format, parse};

const RSS: &str = r#"<rss version="2.0"><channel><item><title>x</title></item></channel></rss>"#;

fn assert_resyncs(input: &str, version: FeedVersion) -> Result<()> {
    assert_eq!(detect_format(input.as_bytes()), version, "{input}");
    let feed = parse(input.as_bytes())?;
    assert_eq!(feed.version, version, "{input}");
    assert_eq!(feed.entries.len(), 1, "{input}");
    assert_eq!(feed.entries[0].title.as_deref(), Some("x"), "{input}");
    assert!(feed.bozo, "{input}");
    Ok(())
}

#[test]
fn resync_past_two_unclosed_paragraphs() -> Result<()> {
    assert_resyncs(&format!("<p><p>{RSS}"), FeedVersion::Rss20)
}

#[test]
fn resync_past_unclosed_paragraph_with_trailing_one() -> Result<()> {
    assert_resyncs(&format!("<p>{RSS}<p>trailer</p>"), FeedVersion::Rss20)
}

#[test]
fn resync_past_unclosed_paragraph_before_a_closed_one() -> Result<()> {
    assert_resyncs(&format!("<p><p></p>{RSS}"), FeedVersion::Rss20)
}

#[test]
fn resync_past_unclosed_div_before_an_atom_feed_holding_divs() -> Result<()> {
    assert_resyncs(
        r#"<div><feed xmlns="http://www.w3.org/2005/Atom"><entry><title>x</title><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml">y</div></content></entry></feed>"#,
        FeedVersion::Atom10,
    )
}

#[test]
fn resync_past_many_unclosed_elements_stays_linear() -> Result<()> {
    assert_resyncs(
        &format!("{}{RSS}", "<p>".repeat(100_000)),
        FeedVersion::Rss20,
    )
}

// Pins behaviour that must not change: a root quoted inside a page is not a feed.
#[test]
fn resync_rejects_a_feed_root_inside_a_page() {
    for page in [
        r#"<html><body><pre><rss version="2.0"></pre></body></html>"#,
        r#"<html><head><script>var s = "</p><feed>";</script></head></html>"#,
        r"<!DOCTYPE html><html><br><div><rdf:RDF></div></html>",
    ] {
        assert_eq!(
            detect_format(page.as_bytes()),
            FeedVersion::Unknown,
            "{page}"
        );
    }
}
