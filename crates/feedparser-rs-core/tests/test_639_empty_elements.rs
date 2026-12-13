//! #639: empty elements outside the #619 list must not overwrite earlier values,
//! add empty records or block later fallbacks.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{atom, entry, feed_itunes, item, rss};
use feedparser_rs::{ParsedFeed, Result};

fn both_feeds(fragment: &str) -> Result<[ParsedFeed; 2]> {
    Ok([rss(fragment)?, atom(fragment)?])
}

#[test]
fn feed_itunes_text_elements_keep_the_earlier_value() -> Result<()> {
    for (tag, value) in [
        ("author", "a"),
        ("subtitle", "a"),
        ("summary", "a"),
        ("type", "episodic"),
        ("complete", "yes"),
    ] {
        let fragment = format!("<itunes:{tag}>{value}</itunes:{tag}><itunes:{tag}></itunes:{tag}>");
        for feed in both_feeds(&fragment)? {
            let meta = feed_itunes(&feed)?;
            let got = match tag {
                "author" => &meta.author,
                "subtitle" => &meta.subtitle,
                "summary" => &meta.summary,
                "type" => &meta.podcast_type,
                _ => &meta.complete,
            };
            assert_eq!(got.as_deref(), Some(value), "itunes:{tag}");
            assert!(!feed.bozo, "itunes:{tag}");
        }
    }
    Ok(())
}

#[test]
fn feed_itunes_structured_elements_keep_the_earlier_value() -> Result<()> {
    for feed in both_feeds(
        "<itunes:explicit>yes</itunes:explicit><itunes:explicit></itunes:explicit>\
         <itunes:keywords>k</itunes:keywords><itunes:keywords></itunes:keywords>\
         <itunes:block>yes</itunes:block><itunes:block></itunes:block>",
    )? {
        let meta = feed_itunes(&feed)?;
        assert_eq!(meta.explicit, Some(true));
        assert_eq!(meta.keywords, ["k"]);
        assert_eq!(meta.block, Some(1));
        assert!(!feed.bozo);
    }
    Ok(())
}

#[test]
fn atom_summary_falls_back_to_content_after_an_empty_summary() -> Result<()> {
    let feed = entry("<summary></summary><content>body</content>")?;
    assert_eq!(feed.entries[0].summary.as_deref(), Some("body"));
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn media_title_and_description_fill_after_empty_title_and_summary() -> Result<()> {
    let feed = entry("<title></title><media:title>mt</media:title>")?;
    assert_eq!(feed.entries[0].title.as_deref(), Some("mt"));
    let feed = entry("<summary></summary><media:description>md</media:description>")?;
    assert_eq!(feed.entries[0].summary.as_deref(), Some("md"));
    let feed = item("<title></title><media:title>mt</media:title>")?;
    assert_eq!(feed.entries[0].title.as_deref(), Some("mt"));
    let feed = item("<description></description><media:description>md</media:description>")?;
    assert_eq!(feed.entries[0].summary.as_deref(), Some("md"));
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn channel_editor_elements_keep_the_earlier_value() -> Result<()> {
    let single = rss("<managingEditor>a@b.c (A)</managingEditor><webMaster>w@b.c (W)</webMaster>")?;
    let doubled = rss(
        "<managingEditor>a@b.c (A)</managingEditor><managingEditor></managingEditor>\
         <webMaster>w@b.c (W)</webMaster><webMaster></webMaster>",
    )?;
    assert!(single.feed.author.is_some());
    assert_eq!(doubled.feed.author, single.feed.author);
    assert_eq!(doubled.feed.publisher, single.feed.publisher);
    assert!(!doubled.bozo);
    Ok(())
}

#[test]
fn atom_source_children_keep_the_earlier_value() -> Result<()> {
    let feed = entry("<source><title>t</title><title></title><id>i</id><id></id></source>")?;
    let source = feed.entries[0].source.as_ref();
    assert_eq!(source.and_then(|s| s.title.as_deref()), Some("t"));
    assert_eq!(source.and_then(|s| s.id.as_deref()), Some("i"));
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn lone_empty_atom_content_adds_no_block_and_no_summary() -> Result<()> {
    let feed = entry("<content></content>")?;
    assert!(feed.entries[0].content.is_empty());
    assert_eq!(feed.entries[0].summary, None);
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn lone_empty_atom_author_and_contributor_add_no_record() -> Result<()> {
    let feed = entry("<author></author><contributor></contributor>")?;
    assert!(feed.entries[0].authors.is_empty());
    assert!(feed.entries[0].contributors.is_empty());
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn lone_empty_updated_and_published_leave_the_field_unset() -> Result<()> {
    let feed = entry("<updated></updated><published></published>")?;
    assert_eq!(feed.entries[0].updated_str, None);
    assert_eq!(feed.entries[0].published_str, None);
    let feed = atom("<updated></updated>")?;
    assert_eq!(feed.feed.updated_str, None);
    Ok(())
}
