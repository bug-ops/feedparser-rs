//! #703: a permalink guid before `link` does not add a second alternate link.

use feedparser_rs::{Entry, Result, parse};

fn item(body: &str) -> Result<Entry> {
    let xml = format!("<rss version=\"2.0\"><channel><item>{body}</item></channel></rss>");
    Ok(parse(xml.as_bytes())?.entries.remove(0))
}

fn alternates(entry: &Entry) -> Vec<&str> {
    entry
        .links
        .iter()
        .filter(|l| l.rel.as_deref() == Some("alternate"))
        .map(|l| l.href.as_str())
        .collect()
}

#[test]
fn parse_guid_then_link_gives_one_alternate_from_link() -> Result<()> {
    for link in ["http://a/1", "http://a/2"] {
        let e = item(&format!(
            "<guid isPermaLink=\"true\">http://a/1</guid><link>{link}</link>"
        ))?;
        assert_eq!(alternates(&e), [link]);
        assert_eq!(e.link.as_deref(), Some(link));
    }
    Ok(())
}

#[test]
fn parse_link_then_guid_gives_one_alternate() -> Result<()> {
    let e = item("<link>http://a/1</link><guid isPermaLink=\"true\">http://a/1</guid>")?;
    assert_eq!(alternates(&e), ["http://a/1"]);
    Ok(())
}
