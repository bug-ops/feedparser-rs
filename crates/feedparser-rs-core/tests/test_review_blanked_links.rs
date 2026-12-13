//! A URL blanked for its scheme is not stored as a link (#683, #703).

use feedparser_rs::{Entry, Result, parse};

fn rss_item(body: &str) -> Result<Entry> {
    let xml = format!(
        "<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\"><channel><item>{body}</item></channel></rss>"
    );
    Ok(parse(xml.as_bytes())?.entries.remove(0))
}

fn atom_entry(body: &str) -> Result<Entry> {
    let xml = format!("<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry>{body}</entry></feed>");
    Ok(parse(xml.as_bytes())?.entries.remove(0))
}

fn hrefs(entry: &Entry) -> Vec<&str> {
    entry.links.iter().map(|l| l.href.as_str()).collect()
}

#[test]
fn parse_non_url_guid_is_not_a_link() -> Result<()> {
    let e = rss_item("<guid>urn:uuid:1</guid>")?;
    assert_eq!(e.link, None);
    assert!(e.links.is_empty());
    Ok(())
}

#[test]
fn parse_blanked_link_does_not_hide_a_good_one() -> Result<()> {
    let bad = "<link href=\"javascript:x\"/>";
    let good = "<link href=\"http://good.example/\"/>";
    for e in [
        atom_entry(&format!("{bad}{good}"))?,
        rss_item("<link>http://good.example/</link><atom:link href=\"javascript:x\"/>")?,
        rss_item("<link>javascript:x</link><guid>http://good.example/</guid>")?,
    ] {
        assert_eq!(e.link.as_deref(), Some("http://good.example/"));
        assert_eq!(hrefs(&e), ["http://good.example/"]);
    }
    Ok(())
}

#[test]
fn parse_rss10_blanked_link_is_not_stored() -> Result<()> {
    let feed = parse(
        br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel/><item><link>javascript:x</link></item></rdf:RDF>"#,
    )?;
    assert_eq!(feed.entries[0].link, None);
    assert!(feed.entries[0].links.is_empty());
    Ok(())
}

#[test]
fn parse_blanked_feed_link_does_not_hide_a_good_one() -> Result<()> {
    let good = "http://good.example/";
    for xml in [
        format!(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\"><link href=\"javascript:x\"/><link href=\"{good}\"/></feed>"
        ),
        format!(
            "<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\"><channel><link>javascript:x</link><atom:link href=\"javascript:x\"/><link>{good}</link></channel></rss>"
        ),
        format!(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns=\"http://purl.org/rss/1.0/\"><channel><link>javascript:x</link><link>{good}</link></channel></rdf:RDF>"
        ),
    ] {
        let feed = parse(xml.as_bytes())?.feed;
        assert_eq!(feed.link.as_deref(), Some(good), "{xml}");
        let hrefs: Vec<&str> = feed.links.iter().map(|l| l.href.as_str()).collect();
        assert_eq!(hrefs, [good], "{xml}");
    }
    Ok(())
}

#[test]
fn parse_blanked_enclosure_is_not_stored() -> Result<()> {
    let e = rss_item("<enclosure url=\"javascript:x\" type=\"a/b\" length=\"1\"/>")?;
    assert!(e.enclosures.is_empty());
    assert!(e.links.is_empty());
    Ok(())
}

#[test]
fn parse_blanked_source_link_does_not_hide_a_good_one() -> Result<()> {
    let e = atom_entry(
        "<source><link href=\"javascript:x\"/><link href=\"http://good.example/\"/></source>",
    )?;
    let source = e.source.expect("source");
    assert_eq!(source.link.as_deref(), Some("http://good.example/"));
    assert_eq!(source.links.len(), 1);
    Ok(())
}
