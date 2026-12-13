//! #700: a damaged prolog does not make the feed unrecognized.

use feedparser_rs::{FeedVersion, Result, parse};

const PREFIXES: [&str; 4] = [
    "<?xml version=\"1.0\" encoding=\"UTF-8\">\n",
    "<?xml version=\"1.0\"?><?xml-stylesheet href=\"a\">\n",
    "<br />\n<b>Warning</b>: x in <b>y</b><br />\n<?xml version=\"1.0\"?>\n",
    "<!DOCTYPE rss [>\n",
];

fn assert_recovered(document: &str, version: FeedVersion) -> Result<()> {
    for prefix in PREFIXES {
        let feed = parse(format!("{prefix}{document}").as_bytes())?;
        assert_eq!(feed.version, version, "{prefix:?}");
        assert!(feed.bozo, "{prefix:?}");
        let titles: Vec<_> = feed
            .entries
            .iter()
            .filter_map(|e| e.title.as_deref())
            .collect();
        assert_eq!(titles, ["A", "B"], "{prefix:?}");
    }
    Ok(())
}

#[test]
fn parse_rss20_after_damaged_prolog_is_recovered() -> Result<()> {
    assert_recovered(
        "<rss version=\"2.0\"><channel><item><title>A</title></item><item><title>B</title></item></channel></rss>",
        FeedVersion::Rss20,
    )
}

#[test]
fn parse_atom_after_damaged_prolog_is_recovered() -> Result<()> {
    assert_recovered(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>A</title></entry><entry><title>B</title></entry></feed>",
        FeedVersion::Atom10,
    )
}

#[test]
fn parse_rss10_after_damaged_prolog_is_recovered() -> Result<()> {
    assert_recovered(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns=\"http://purl.org/rss/1.0/\"><channel><title>T</title></channel><item><title>A</title></item><item><title>B</title></item></rdf:RDF>",
        FeedVersion::Rss10,
    )
}
