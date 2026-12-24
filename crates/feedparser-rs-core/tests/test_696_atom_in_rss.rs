//! #696: Atom elements inside RSS 2.0 items and channels are read, last value wins.

use feedparser_rs::{Entry, ParsedFeed, Result, parse};

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(
        format!("<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel>{channel}</channel></rss>")
            .as_bytes(),
    )
}

fn item(body: &str) -> Result<Entry> {
    Ok(rss(&format!("<item>{body}</item>"))?.entries.remove(0))
}

/// Parses the two elements in both orders and checks that the later one wins.
fn assert_last_wins(
    first: (&str, &str),
    second: (&str, &str),
    view: fn(&Entry) -> Option<String>,
) -> Result<()> {
    for (a, b) in [(first, second), (second, first)] {
        let entry = item(&format!("{}{}", a.0, b.0))?;
        assert_eq!(view(&entry).as_deref(), Some(b.1), "{}{}", a.0, b.0);
    }
    Ok(())
}

#[test]
fn parse_atom_links_and_updated_in_item_are_read() -> Result<()> {
    let feed = rss(
        "<atom:id>tag:x,1</atom:id><item><atom:link rel=\"enclosure\" href=\"http://a/e.mp3\" type=\"audio/mpeg\" length=\"5\"/><atom:link rel=\"replies\" href=\"http://a/r\" type=\"text/html\"/><atom:updated>2026-11-08T14:23:43Z</atom:updated></item>",
    )?;
    let e = &feed.entries[0];
    assert_eq!(e.links.len(), 2);
    assert_eq!(e.enclosures.len(), 1);
    assert!(e.updated.is_some());
    assert_eq!(feed.feed.id.as_deref(), Some("tag:x,1"));
    Ok(())
}

#[test]
fn parse_atom_author_in_channel_is_read() -> Result<()> {
    let feed = rss("<atom:author><atom:name>N</atom:name></atom:author>")?;
    assert_eq!(feed.feed.author.as_deref(), Some("N"));
    assert_eq!(feed.feed.authors.len(), 1);
    Ok(())
}

#[test]
fn parse_title_and_atom_title_last_wins_with_matching_detail() -> Result<()> {
    assert_last_wins(
        ("<title>core</title>", "core"),
        ("<atom:title>ns</atom:title>", "ns"),
        |e| {
            assert_eq!(
                e.title_detail.as_ref().map(|d| d.value.as_str()),
                e.title.as_deref()
            );
            e.title.clone()
        },
    )
}

#[test]
fn parse_link_and_atom_alternate_last_wins_without_duplicate() -> Result<()> {
    assert_last_wins(
        ("<link>http://a/core</link>", "http://a/core"),
        (
            "<atom:link rel=\"alternate\" href=\"http://a/ns\"/>",
            "http://a/ns",
        ),
        |e| e.link.as_deref().map(String::from),
    )?;
    let e = item("<link>http://a/x</link><atom:link href=\"http://a/x\"/>")?;
    assert_eq!(e.links.len(), 1);
    Ok(())
}

#[test]
fn parse_enclosure_and_atom_enclosure_of_one_url_are_not_duplicated() -> Result<()> {
    let core = "<enclosure url=\"http://a/e\" type=\"a/b\" length=\"1\"/>";
    let ns = "<atom:link rel=\"enclosure\" href=\"http://a/e\" type=\"a/b\" length=\"1\"/>";
    for body in [format!("{core}{ns}"), format!("{ns}{core}")] {
        assert_eq!(item(&body)?.enclosures.len(), 1, "{body}");
    }
    Ok(())
}

#[test]
fn parse_guid_and_atom_id_last_wins() -> Result<()> {
    assert_last_wins(
        ("<guid isPermaLink=\"false\">core</guid>", "core"),
        ("<atom:id>ns</atom:id>", "ns"),
        |e| e.id.as_ref().map(ToString::to_string),
    )?;
    let e = item("<guid>http://a/g</guid><atom:id>ns</atom:id>")?;
    assert_ne!(e.guidislink, Some(true));
    Ok(())
}

#[test]
fn parse_pub_date_and_atom_published_last_wins() -> Result<()> {
    assert_last_wins(
        (
            "<pubDate>2026-01-01T00:00:00Z</pubDate>",
            "2026-01-01T00:00:00Z",
        ),
        (
            "<atom:published>2026-02-02T00:00:00Z</atom:published>",
            "2026-02-02T00:00:00Z",
        ),
        |e| e.published_str.clone(),
    )
}

#[test]
fn parse_description_and_atom_summary_last_wins() -> Result<()> {
    assert_last_wins(
        ("<description>core</description>", "core"),
        ("<atom:summary>ns</atom:summary>", "ns"),
        |e| e.summary.clone(),
    )
}

#[test]
fn parse_atom_content_and_content_encoded_append_in_document_order() -> Result<()> {
    let e = item(
        "<atom:content type=\"text\">one</atom:content><content:encoded>two</content:encoded>",
    )?;
    let values: Vec<_> = e.content.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["one", "two"]);
    assert!(e.summary.is_some());
    Ok(())
}

#[test]
fn parse_atom_category_is_a_tag() -> Result<()> {
    let e = item("<atom:category term=\"t\"/>")?;
    assert_eq!(
        e.tags.iter().map(|t| t.term.as_str()).collect::<Vec<_>>(),
        ["t"]
    );
    Ok(())
}
