//! #608: entries skipped over `max_entries` must not corrupt the nesting depth counter,
//! so the nesting limit still triggers for content that follows them.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse_with_limits};

const OVER_LIMIT_ENTRIES: usize = 6;
const NEST: usize = 8;

/// Limit that a correctly counted tree of `NEST` extra levels exceeds, but a counter
/// pushed down to zero by double decrements would not.
const MAX_DEPTH: usize = NEST + 2;

fn nested() -> String {
    format!("{}x{}", "<x>".repeat(NEST), "</x>".repeat(NEST))
}

fn limits() -> ParserLimits {
    ParserLimits::default()
        .with_max_entries(1)
        .with_max_nesting_depth(MAX_DEPTH)
}

fn parse_doc(doc: &str) -> Result<ParsedFeed> {
    parse_with_limits(doc.as_bytes(), limits())
}

#[test]
fn rss_image_after_over_limit_items_still_hits_the_nesting_limit() -> Result<()> {
    let items = "<item><title>i</title></item>".repeat(OVER_LIMIT_ENTRIES + 1);
    let doc = format!(
        "<rss version=\"2.0\"><channel>{items}<image><url>http://e/i.png</url>{}</image></channel></rss>",
        nested()
    );
    let feed = parse_doc(&doc)?;
    assert_eq!(feed.entries.len(), 1);
    assert!(feed.bozo);
    assert!(feed.feed.image.is_none(), "{:?}", feed.feed.image);
    Ok(())
}

#[test]
fn atom_author_after_over_limit_entries_still_hits_the_nesting_limit() -> Result<()> {
    let entries = "<entry><title>e</title></entry>".repeat(OVER_LIMIT_ENTRIES + 1);
    let doc = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\">{entries}<author><name>n</name>{}</author></feed>",
        nested()
    );
    let feed = parse_doc(&doc)?;
    assert_eq!(feed.entries.len(), 1);
    assert!(feed.bozo);
    assert!(feed.feed.author.is_none(), "{:?}", feed.feed.author);
    Ok(())
}

#[test]
fn rss10_image_after_over_limit_items_still_hits_the_nesting_limit() -> Result<()> {
    let items =
        "<item rdf:about=\"http://e/i\"><title>i</title></item>".repeat(OVER_LIMIT_ENTRIES + 1);
    let doc = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns=\"http://purl.org/rss/1.0/\"><channel rdf:about=\"http://e/\"><title>T</title></channel>{items}<image><url>http://e/i.png</url>{}</image></rdf:RDF>",
        nested()
    );
    let feed = parse_doc(&doc)?;
    assert_eq!(feed.entries.len(), 1);
    assert!(feed.bozo);
    assert!(feed.feed.image.is_none(), "{:?}", feed.feed.image);
    Ok(())
}
