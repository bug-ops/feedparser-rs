//! #641: a mismatched end tag must not drop the enclosing entry and every later one.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or(""))
        .collect()
}

#[test]
fn rss_unclosed_br_keeps_both_items() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><item><title>a</title><description>x<br></description></item><item><title>b</title></item></channel></rss>",
    )?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["a", "b"]);
    Ok(())
}

#[test]
fn atom_mismatched_end_tag_keeps_the_later_entry() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>E</title><foo><bar>x</foo><id>e1</id></entry><entry><title>E2</title></entry></feed>",
    )?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 2);
    assert_eq!(feed.entries[1].title.as_deref(), Some("E2"));
    Ok(())
}

#[test]
fn atom_unclosed_br_in_xhtml_keeps_the_later_entry() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><content type=\"xhtml\"><div><p>a<br></p></div></content></entry><entry><title>E2</title></entry></feed>",
    )?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 2);
    assert_eq!(feed.entries[1].title.as_deref(), Some("E2"));
    Ok(())
}

#[test]
fn stray_end_tags_deeper_than_the_document_leave_later_items_intact() -> Result<()> {
    let stray = "</b>".repeat(200);
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><title>a</title>{stray}</item><item><title>b</title></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["a", "b"]);
    Ok(())
}

#[test]
fn excess_nesting_in_a_description_keeps_both_items_and_the_depth_bozo() -> Result<()> {
    let limits = ParserLimits::default();
    let depth = 2 * limits.max_nesting_depth;
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><title>a</title><description>{}x{}</description></item><item><title>b</title></item></channel></rss>",
        "<b>".repeat(depth),
        "</b>".repeat(depth)
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["a", "b"]);
    Ok(())
}
