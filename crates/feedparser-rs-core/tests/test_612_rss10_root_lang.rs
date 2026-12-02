//! #612: an RSS 1.0 feed without its own language falls back to the root `xml:lang`.

use feedparser_rs::{Result, parse};

fn rdf_root(root_attrs: &str, channel: &str) -> Result<feedparser_rs::ParsedFeed> {
    parse(
        format!(
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/" {root_attrs}><channel rdf:about="http://e/"><title>T</title>{channel}</channel></rdf:RDF>"#
        )
        .as_bytes(),
    )
}

#[test]
fn root_xml_lang_fills_the_feed_language() -> Result<()> {
    let feed = rdf_root(r#"xml:lang="fr""#, "")?;
    assert!(!feed.bozo);
    assert_eq!(feed.feed.language.as_deref(), Some("fr"));
    Ok(())
}

#[test]
fn dc_language_wins_over_the_root() -> Result<()> {
    let feed = rdf_root(r#"xml:lang="fr""#, "<dc:language>de</dc:language>")?;
    assert_eq!(feed.feed.language.as_deref(), Some("de"));
    Ok(())
}

#[test]
fn empty_dc_language_is_ignored_and_the_root_fills_in() -> Result<()> {
    for empty in ["<dc:language/>", "<dc:language></dc:language>"] {
        let feed = rdf_root(r#"xml:lang="fr""#, empty)?;
        assert!(!feed.bozo);
        assert_eq!(feed.feed.language.as_deref(), Some("fr"), "{empty}");
    }
    Ok(())
}

#[test]
fn empty_root_xml_lang_gives_none() -> Result<()> {
    let feed = rdf_root(r#"xml:lang="""#, "")?;
    assert_eq!(feed.feed.language, None);
    Ok(())
}
