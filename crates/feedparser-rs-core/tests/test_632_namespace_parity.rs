//! #632: iTunes and Media RSS elements give the same result in RSS 2.0 and Atom.
//!
//! One fragment is parsed as an RSS item / Atom entry and as an RSS channel / Atom feed;
//! the namespace-derived fields and the bozo flag must agree.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{atom, entry, item, rss};
use feedparser_rs::{Entry, FeedMeta, ParsedFeed, Result};

fn entry_view(e: &Entry) -> String {
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        e.itunes,
        e.media_thumbnail,
        e.media_content,
        e.media_credit,
        e.media_copyright,
        e.media_rating,
        e.media_keywords,
        e.media_description,
        e.media_title,
        e.author
    )
}

fn feed_view(f: &FeedMeta) -> String {
    format!("{:?}|{:?}", f.itunes, f.media_thumbnail)
}

fn assert_entry_parity(fragment: &str) -> Result<()> {
    let (r, a): (ParsedFeed, ParsedFeed) = (item(fragment)?, entry(fragment)?);
    assert_eq!(r.bozo, a.bozo, "bozo for {fragment}");
    assert_eq!(
        entry_view(&r.entries[0]),
        entry_view(&a.entries[0]),
        "entry fragment {fragment}"
    );
    Ok(())
}

fn assert_feed_parity(fragment: &str) -> Result<()> {
    let (r, a) = (rss(fragment)?, atom(fragment)?);
    assert_eq!(r.bozo, a.bozo, "bozo for {fragment}");
    assert_eq!(
        feed_view(&r.feed),
        feed_view(&a.feed),
        "feed fragment {fragment}"
    );
    Ok(())
}

#[test]
fn media_credit_rating_copyright_agree_on_entries() -> Result<()> {
    for fragment in [
        r#"<media:credit role="author" scheme="urn:ebu">Jo</media:credit>"#,
        r#"<media:rating scheme="urn:simple">adult</media:rating>"#,
        r#"<media:copyright url="http://example.com/c">(c) Me</media:copyright>"#,
        "<media:rating></media:rating><media:credit></media:credit><media:copyright></media:copyright>",
        r#"<media:thumbnail url="http://example.com/t.png" width="10" height="5"/>"#,
        r#"<media:content url="http://example.com/a.mp3" type="audio/mpeg"><media:title>mt</media:title><media:credit>C</media:credit></media:content>"#,
        "<media:keywords>k1,k2</media:keywords><media:description>d</media:description><media:title>t</media:title>",
    ] {
        assert_entry_parity(fragment)?;
    }
    Ok(())
}

#[test]
fn media_group_children_agree_on_entries() -> Result<()> {
    assert_entry_parity(
        r#"<media:group><media:content url="http://example.com/a.mp3"/><media:keywords>a, b</media:keywords></media:group>"#,
    )
}

#[test]
fn itunes_entry_elements_agree() -> Result<()> {
    for fragment in [
        "<itunes:author>A</itunes:author><itunes:duration>1:02</itunes:duration><itunes:explicit>yes</itunes:explicit>",
        "<itunes:episode>3</itunes:episode><itunes:season>2</itunes:season><itunes:episodeType>full</itunes:episodeType>",
        "<itunes:subtitle>s</itunes:subtitle><itunes:summary>m</itunes:summary><itunes:title>t</itunes:title>",
        "<itunes:author></itunes:author><itunes:summary></itunes:summary>",
    ] {
        assert_entry_parity(fragment)?;
    }
    Ok(())
}

#[test]
fn itunes_and_media_feed_elements_agree() -> Result<()> {
    for fragment in [
        "<itunes:owner><itunes:name>N</itunes:name><itunes:email>e@x.org</itunes:email></itunes:owner>",
        r#"<itunes:category text="Tech"><itunes:category text="Gadgets"/></itunes:category>"#,
        r#"<itunes:image href="http://example.com/i.png"/><itunes:explicit>no</itunes:explicit><itunes:type>serial</itunes:type>"#,
        "<itunes:new-feed-url>http://example.com/new</itunes:new-feed-url><itunes:complete>Yes</itunes:complete><itunes:block>yes</itunes:block>",
        r#"<media:thumbnail url="http://example.com/t.png"/>"#,
    ] {
        assert_feed_parity(fragment)?;
    }
    Ok(())
}
