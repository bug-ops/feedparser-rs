//! #680: Atom `generator` `uri`/`version` and `content` `src` are unescaped.

use feedparser_rs::{ParsedFeed, Result, parse};

fn atom(amp: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>F</title><generator uri="http://g/?a=1{amp}b=2" version="1{amp}2">g</generator><entry><id>1</id><content src="http://c/?a=1{amp}b=2" type="text/html"/></entry></feed>"#
        )
        .as_bytes(),
    )
}

fn assert_decoded(feed: &ParsedFeed) {
    let generator = feed.feed.generator_detail.as_ref();
    assert_eq!(
        generator.and_then(|g| g.href.as_deref()),
        Some("http://g/?a=1&b=2")
    );
    assert_eq!(generator.and_then(|g| g.version.as_deref()), Some("1&2"));
    let src = feed.entries[0]
        .content
        .first()
        .and_then(|c| c.src.as_deref());
    assert_eq!(src, Some("http://c/?a=1&b=2"));
}

#[test]
fn escaped_ampersands_are_decoded_without_bozo() -> Result<()> {
    let feed = atom("&amp;")?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_decoded(&feed);
    Ok(())
}

#[test]
fn bare_ampersands_are_recovered_with_bozo() -> Result<()> {
    let feed = atom("&")?;
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Bare ampersand in attribute value")
    );
    assert_decoded(&feed);
    Ok(())
}
