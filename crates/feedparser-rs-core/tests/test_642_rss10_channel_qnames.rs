//! #642: the RSS 1.0 channel matches `title`/`link`/`description` by qualified name.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{rdf, rss};
use feedparser_rs::Result;

#[test]
fn dc_title_does_not_replace_the_native_title() -> Result<()> {
    let feed = rdf("<title>native</title><dc:title>dc</dc:title>")?;
    assert!(!feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("native"));
    Ok(())
}

#[test]
fn media_title_does_not_replace_the_native_title() -> Result<()> {
    let feed = rdf("<title>native</title><media:title>media</media:title>")?;
    assert!(!feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("native"));
    Ok(())
}

#[test]
fn dc_title_alone_fills_a_missing_title_as_on_rss20() -> Result<()> {
    let from_rdf = rdf("<dc:title>dc</dc:title>")?;
    let from_rss = rss("<dc:title>dc</dc:title>")?;
    assert_eq!(from_rdf.feed.title, from_rss.feed.title);
    Ok(())
}

#[test]
fn dc_description_does_not_replace_the_native_description_as_on_rss20() -> Result<()> {
    let fragment = "<description>native</description><dc:description>dc</dc:description>";
    let from_rdf = rdf(fragment)?;
    let from_rss = rss(fragment)?;
    assert_eq!(from_rdf.feed.subtitle, from_rss.feed.subtitle);
    assert_eq!(from_rdf.feed.subtitle.as_deref(), Some("native"));
    Ok(())
}
