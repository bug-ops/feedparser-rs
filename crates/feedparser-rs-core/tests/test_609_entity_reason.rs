//! #609: one bozo reason for unresolved entities, wherever they appear.

use feedparser_rs::{Result, parse};

const REASON: &str = "Unresolvable entity in text";

fn check(documents: &[String]) -> Result<()> {
    for data in documents {
        let feed = parse(data.as_bytes())?;
        assert!(feed.bozo, "{data}");
        assert_eq!(feed.bozo_exception.as_deref(), Some(REASON), "{data}");
    }
    Ok(())
}

fn rss(body: &str) -> String {
    format!(r#"<rss version="2.0"><channel>{body}</channel></rss>"#)
}

fn atom(body: &str) -> String {
    format!(r#"<feed xmlns="http://www.w3.org/2005/Atom">{body}</feed>"#)
}

fn rss10(body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">{body}</rdf:RDF>"#
    )
}

#[test]
fn rss20_channel_and_item_fields() -> Result<()> {
    check(&[
        rss("<title>a &nope; b</title>"),
        rss("<description>a &nope; b</description>"),
        rss("<link>http://a/&nope;</link>"),
        rss("<item><title>a &nope; b</title></item>"),
        rss("<item><description>a &nope; b</description></item>"),
    ])
}

#[test]
fn atom_feed_and_entry_fields() -> Result<()> {
    check(&[
        atom("<id>a &nope; b</id>"),
        atom("<title>a &nope; b</title>"),
        atom("<entry><title>a &nope; b</title></entry>"),
        atom("<entry><id>a &nope; b</id></entry>"),
    ])
}

#[test]
fn rss10_channel_and_item_fields() -> Result<()> {
    check(&[
        rss10("<channel><title>a &nope; b</title></channel>"),
        rss10("<channel/><item><title>a &nope; b</title></item>"),
    ])
}
