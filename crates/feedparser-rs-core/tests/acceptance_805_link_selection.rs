//! Acceptance tests for #805: which Atom link fills `link`, `license` and `next_url`.
//!
//! They describe current behaviour: they exist to fail when a condition of the link parsers
//! changes.

use feedparser_rs::{ParsedFeed, Result, parse};

fn atom(body: &str) -> Result<ParsedFeed> {
    parse(format!("<feed xmlns=\"http://www.w3.org/2005/Atom\">{body}</feed>").as_bytes())
}

fn rss_item(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\
             <channel><item>{body}</item></channel></rss>"
        )
        .as_bytes(),
    )
}

const ONE: &str = "http://e.com/1";
const TWO: &str = "http://e.com/2";

/// The `rel` attribute, then what a link with it fills: `link`, `license`, `next_url`.
const RELS: [(&str, bool, bool, bool); 5] = [
    ("", true, false, false),
    ("rel=\"alternate\"", true, false, false),
    ("rel=\"license\"", false, true, false),
    ("rel=\"next\"", false, false, true),
    ("rel=\"related\"", false, false, false),
];

/// Two links of one `rel`: the first fills the slot, both are listed.
fn pair(element: &str, rel: &str) -> String {
    format!("<{element} {rel} href=\"{ONE}\"/><{element} {rel} href=\"{TWO}\"/>")
}

/// A rejected link before a good one.
fn rejected_first(element: &str, rel: &str) -> String {
    format!("<{element} {rel} href=\"javascript:x\"/><{element} {rel} href=\"{TWO}\"/>")
}

fn filled(fills: bool, url: &str) -> Option<&str> {
    fills.then_some(url)
}

#[test]
fn parse_feed_link_fills_the_slot_of_its_rel() -> Result<()> {
    for (rel, link, license, next) in RELS {
        for (body, first, count) in [
            (pair("link", rel), ONE, 2),
            (rejected_first("link", rel), TWO, 1),
        ] {
            let feed = atom(&body)?;
            let meta = &feed.feed;
            assert_eq!(meta.link.as_deref(), filled(link, first), "{body}");
            assert_eq!(meta.license.as_deref(), filled(license, first), "{body}");
            assert_eq!(meta.next_url.as_deref(), filled(next, first), "{body}");
            assert_eq!(meta.links.len(), count, "{body}");
            assert_eq!(meta.links[0].href, first, "{body}");
        }
    }
    Ok(())
}

#[test]
fn parse_entry_link_fills_the_slot_of_its_rel() -> Result<()> {
    for (rel, link, license, _) in RELS {
        for (body, first, count) in [
            (pair("link", rel), ONE, 2),
            (rejected_first("link", rel), TWO, 1),
        ] {
            let feed = atom(&format!("<entry>{body}</entry>"))?;
            let entry = &feed.entries[0];
            assert_eq!(entry.link.as_deref(), filled(link, first), "{body}");
            assert_eq!(entry.license.as_deref(), filled(license, first), "{body}");
            assert_eq!(entry.links.len(), count, "{body}");
            assert_eq!(entry.links[0].href, first, "{body}");
        }
    }
    Ok(())
}

#[test]
fn parse_rss_atom_link_fills_the_slot_of_its_rel() -> Result<()> {
    for (rel, link, license, _) in RELS {
        for (body, first, count) in [
            (pair("atom:link", rel), ONE, 2),
            (rejected_first("atom:link", rel), TWO, 1),
        ] {
            let feed = rss_item(&body)?;
            let entry = &feed.entries[0];
            // A second alternate link takes the place of the first as `link`.
            let linked = if count == 2 { TWO } else { first };
            assert_eq!(entry.link.as_deref(), filled(link, linked), "{body}");
            assert_eq!(entry.license.as_deref(), filled(license, first), "{body}");
            assert_eq!(entry.links.len(), count, "{body}");
        }
    }
    Ok(())
}

/// What a `link` or `category` element holds is skipped, a rejected link included.
#[test]
fn parse_feed_link_or_category_skips_the_content_of_its_element() -> Result<()> {
    let child = format!("<link href=\"{ONE}\"/>");
    for body in [
        format!("<link href=\"javascript:x\">{child}</link>"),
        // Blank only once checked for its host.
        format!("<link href=\"http://127.0.0.1/x\">{child}</link>"),
        format!("<category term=\"c\">{child}</category>"),
    ] {
        let feed = atom(&body)?;
        assert_eq!(feed.feed.link.as_deref(), None, "{body}");
        assert!(feed.feed.links.is_empty(), "{body}");
    }
    let feed = atom("<category term=\"c\"/>")?;
    let terms: Vec<_> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
    assert_eq!(terms, ["c"]);
    Ok(())
}

#[test]
fn parse_entry_link_lists_an_enclosure_for_its_rel_only() -> Result<()> {
    let feed = atom(&format!(
        "<entry><link href=\"{ONE}\"/><link rel=\"enclosure\" href=\"{TWO}\"/></entry>"
    ))?;
    let urls: Vec<_> = feed.entries[0]
        .enclosures
        .iter()
        .map(|e| e.url.as_str())
        .collect();
    assert_eq!(urls, [TWO]);
    Ok(())
}
