//! #682: link, category, enclosure and media attributes are decoded like other attributes.

use feedparser_rs::{ParsedFeed, Result, parse};

const BARE: &str = "Bare ampersand in attribute value";
const DECODED: &str = "http://e.x/?a=1&b=2";

fn atom(entry: &str) -> Result<ParsedFeed> {
    parse(
        format!(r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>{entry}</entry></feed>"#)
            .as_bytes(),
    )
}

fn atom_body(amp: &str) -> String {
    format!(
        r#"<link href="http://e.x/?a=1{amp}b=2" title="x{amp}y"/><link rel="enclosure" href="http://e.x/?a=1{amp}b=2" type="audio/mpeg"/><category term="t{amp}u" scheme="http://e.x/?a=1{amp}b=2" label="l{amp}m"/>"#
    )
}

fn assert_atom(feed: &ParsedFeed) {
    let entry = &feed.entries[0];
    assert_eq!(entry.link.as_deref(), Some(DECODED));
    assert_eq!(entry.links[0].title.as_deref(), Some("x&y"));
    assert_eq!(entry.enclosures[0].url.as_str(), DECODED);
    let tag = &entry.tags[0];
    assert_eq!(tag.term.as_str(), "t&u");
    assert_eq!(tag.scheme.as_deref(), Some(DECODED));
    assert_eq!(tag.label.as_deref(), Some("l&m"));
}

#[test]
fn escaped_ampersands_are_decoded_without_bozo() -> Result<()> {
    let feed = atom(&atom_body("&amp;"))?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_atom(&feed);
    Ok(())
}

#[test]
fn bare_ampersands_are_recovered_with_bozo() -> Result<()> {
    let feed = atom(&atom_body("&"))?;
    assert_eq!(feed.bozo_exception.as_deref(), Some(BARE));
    assert_atom(&feed);
    Ok(())
}

#[test]
fn rss_enclosure_and_media_urls_are_decoded() -> Result<()> {
    for (amp, bozo) in [("&amp;", false), ("&", true)] {
        let url = format!("http://e.x/?a=1{amp}b=2");
        let xml = format!(
            r#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel><item><enclosure url="{url}" length="1" type="audio/mpeg"/><media:content url="{url}"/><media:thumbnail url="{url}"/></item></channel></rss>"#
        );
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.bozo, bozo, "{:?}", feed.bozo_exception);
        let entry = &feed.entries[0];
        assert_eq!(entry.enclosures[0].url.as_str(), DECODED);
        assert_eq!(entry.media_content[0].url.as_str(), DECODED);
        assert_eq!(entry.media_thumbnail[0].url.as_str(), DECODED);
    }
    Ok(())
}

#[test]
fn character_references_do_not_bypass_url_checks() -> Result<()> {
    let link = |href: &str| -> Result<Option<String>> {
        let feed = parse(
            format!(
                r#"<feed xmlns="http://www.w3.org/2005/Atom" xml:base="http://e.x/"><entry><link href="{href}"/></entry></feed>"#
            )
            .as_bytes(),
        )?;
        Ok(feed.entries[0].link.as_deref().map(String::from))
    };
    for (encoded, plain) in [
        ("http://&#49;27.0.0.1/", "http://127.0.0.1/"),
        ("&#x68;ttp://169.254.169.254/", "http://169.254.169.254/"),
        ("&#47;&#47;127.0.0.1/", "//127.0.0.1/"),
    ] {
        assert_eq!(link(encoded)?, link(plain)?, "{encoded}");
    }
    assert_ne!(
        link("http://&#49;27.0.0.1/")?.as_deref(),
        Some("http://127.0.0.1/")
    );
    Ok(())
}
