//! Holdout acceptance tests for #762 and #763.

use feedparser_rs::{Result, parse};

#[test]
fn parse_recovers_items_around_a_deeply_poisoned_one() -> Result<()> {
    let xml = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns=\"http://purl.org/rss/1.0/\"><channel><title>T</title></channel>\
         <item><title>w</title></item><item><title>x</title>{}\
         <item><title>y</title></item><item><title>z</title></item></rdf:RDF>",
        "<bar>".repeat(700)
    );
    let feed = parse(xml.as_bytes())?;
    let titles: Vec<_> = feed
        .entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect();
    assert_eq!(titles.first(), Some(&"w"), "{titles:?}");
    assert!(titles.ends_with(&["y", "z"]), "{titles:?}");
    Ok(())
}

#[test]
fn parse_recovers_nine_thousand_truncated_left_open_items() -> Result<()> {
    let items = "<item><title>t</title><a><b>".repeat(9000);
    let xml = format!("<rss version=\"2.0\"><channel><title>T</title>{items}");
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 9000);
    Ok(())
}
