//! Recovery of items in an RSS document without `<channel>`, and tolerance of a
//! misspelled Atom namespace URI.

use feedparser_rs::{ParsedFeed, parse};

fn parsed(xml: &str) -> ParsedFeed {
    parse(xml.as_bytes()).unwrap_or_default()
}

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .filter_map(|e| e.title.as_deref())
        .collect()
}

#[test]
fn an_unclosed_item_keeps_the_following_items_without_a_channel() {
    for first in [
        "<item><title>a</title>",
        "<item><title>a</title><description>d",
    ] {
        let feed = parsed(&format!(
            r#"<rss version="2.0">{first}<item><title>b</title></item><item><title>c</title></item></rss>"#
        ));
        assert_eq!(titles(&feed), ["a", "b", "c"], "{first}");
        assert!(feed.bozo, "{first}");
    }
}

#[test]
fn every_item_unclosed_without_a_channel() {
    let feed = parsed(r#"<rss version="2.0"><item><title>a</title><item><title>b</title></rss>"#);
    assert_eq!(titles(&feed), ["a", "b"]);
    assert!(feed.bozo);
}

#[test]
fn well_formed_channelless_items_stay_clean() {
    let feed = parsed(
        r#"<rss version="2.0"><item><title>a</title></item><item><title>b</title></item></rss>"#,
    );
    assert_eq!(titles(&feed), ["a", "b"]);
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
}

#[test]
fn misspelled_atom_namespace_uri_is_the_atom_namespace() {
    for uri in [
        "https://www.w3.org/2005/Atom/",
        "http://www.w3.org/2005/atom",
        "https://purl.org/atom/ns#",
    ] {
        for (prefix, declaration) in [("a:", "xmlns:a"), ("", "xmlns")] {
            let feed = parsed(&format!(
                r#"<{prefix}feed {declaration}="{uri}"><{prefix}title>F</{prefix}title><{prefix}entry><{prefix}title>E</{prefix}title><{prefix}id>i</{prefix}id></{prefix}entry></{prefix}feed>"#
            ));
            let case = format!("{declaration}={uri}");
            assert_eq!(feed.feed.title.as_deref(), Some("F"), "{case}");
            assert_eq!(titles(&feed), ["E"], "{case}");
            assert_eq!(feed.entries[0].id.as_deref(), Some("i"), "{case}");
        }
    }
}
