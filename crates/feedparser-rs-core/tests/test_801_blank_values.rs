//! #801: a URL of only spaces counts as blank.

use feedparser_rs::{Result, parse};

const GOOD: &str = "http://e.com/good";

#[test]
fn parse_keeps_a_good_url_over_a_later_one_of_spaces() -> Result<()> {
    let item = format!(
        r#"<rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0"
        xmlns:media="http://search.yahoo.com/mrss/"><channel><item>
        <source url="{GOOD}">A</source><source url=" ">B</source>
        <podcast:chapters url="{GOOD}" type="t"/><podcast:chapters url="  " type="u"/>
        <media:copyright url="{GOOD}"/><media:copyright url=" "/>
        </item></channel></rss>"#
    );
    let feed = parse(item.as_bytes())?;
    let entry = feed.entries.first();
    let source = entry.and_then(|e| e.source.as_ref());
    assert_eq!(source.and_then(|s| s.href.as_deref()), Some(GOOD));
    let chapters = entry.and_then(|e| e.podcast.as_ref()?.chapters.as_ref());
    assert_eq!(chapters.map(|c| c.url.as_str()), Some(GOOD));
    let copyright = entry.and_then(|e| e.media_copyright.as_ref()?.url.as_deref());
    assert_eq!(copyright, Some(GOOD));

    let atom = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom">
        <generator uri="{GOOD}">A</generator><generator uri=" ">B</generator></feed>"#
    );
    let meta = parse(atom.as_bytes())?.feed;
    let generator = meta.generator_detail.as_ref();
    assert_eq!(generator.and_then(|g| g.href.as_deref()), Some(GOOD));
    Ok(())
}

#[test]
fn parse_keeps_a_good_license_over_a_later_one_of_spaces() -> Result<()> {
    let ns = r#"xmlns:cc="http://backend.userland.com/creativeCommonsRssModule""#;
    let both = format!(r#"<cc:license rdf:resource="{GOOD}"/><cc:license rdf:resource=" "/>"#);
    let rss =
        format!(r#"<rss version="2.0" {ns}><channel>{both}<item>{both}</item></channel></rss>"#);
    let atom = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" {ns}>{both}<entry>{both}</entry></feed>"#
    );
    for xml in [rss, atom] {
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.feed.license.as_deref(), Some(GOOD), "{xml}");
        let entry = feed.entries.first();
        assert_eq!(
            entry.and_then(|e| e.license.as_deref()),
            Some(GOOD),
            "{xml}"
        );
    }
    Ok(())
}

#[test]
fn parse_reads_the_license_text_behind_an_attribute_of_spaces() -> Result<()> {
    let xml = format!(
        r#"<rss version="2.0" xmlns:cc="http://backend.userland.com/creativeCommonsRssModule">
        <channel><cc:license rdf:resource=" ">{GOOD}</cc:license></channel></rss>"#
    );
    let meta = parse(xml.as_bytes())?.feed;
    assert_eq!(meta.license.as_deref(), Some(GOOD));
    Ok(())
}
