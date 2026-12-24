//! Holdout tests for #801.

use feedparser_rs::{Result, parse};

const NS: &str = "xmlns:atom=\"http://www.w3.org/2005/Atom\" \
    xmlns:wfw=\"http://wellformedweb.org/CommentAPI/\"";

fn rss(channel: &str) -> String {
    format!("<rss version=\"2.0\" {NS}><channel><title>t</title>{channel}</channel></rss>")
}

#[test]
fn parse_keeps_good_urls_over_self_closed_and_surrounding_rejected_elements() -> Result<()> {
    let feed = parse(
        rss(
            "<docs>javascript:a</docs><docs>http://e.com/d</docs><docs/><docs>data:x</docs>\
             <item><comments>http://e.com/c</comments><comments/>\
             <wfw:commentRss>http://e.com/w</wfw:commentRss><wfw:commentRss/></item>",
        )
        .as_bytes(),
    )?;
    assert_eq!(feed.feed.docs.as_deref(), Some("http://e.com/d"));
    let entry = &feed.entries[0];
    assert_eq!(entry.comments.as_deref(), Some("http://e.com/c"));
    assert_eq!(entry.wfw_comment_rss.as_deref(), Some("http://e.com/w"));
    Ok(())
}

#[test]
fn parse_keeps_a_good_uri_of_an_atom_author_in_an_rss_item() -> Result<()> {
    let feed = parse(
        rss("<item><atom:author><atom:uri>http://e.com/u</atom:uri>\
             <atom:uri>javascript:x</atom:uri></atom:author></item>")
        .as_bytes(),
    )?;
    let uri = feed.entries[0]
        .author_detail
        .as_ref()
        .and_then(|a| a.uri.as_deref());
    assert_eq!(uri, Some("http://e.com/u"));
    Ok(())
}

#[test]
fn parse_replaces_a_rejected_container_with_a_later_good_one_as_a_whole() -> Result<()> {
    let feed = parse(
        rss("<image><url>javascript:x</url><title>A</title></image>\
             <image><url>http://e.com/b.png</url><title>B</title></image>\
             <image><url>data:x</url><title>C</title></image>\
             <textInput><title>A</title><link>javascript:x</link></textInput>\
             <textInput><title>B</title><link>http://e.com/b</link></textInput>\
             <textInput><title>C</title><link>data:x</link></textInput>")
        .as_bytes(),
    )?;
    let image = feed.feed.image.as_ref();
    assert_eq!(image.map(|i| i.url.as_str()), Some("http://e.com/b.png"));
    assert_eq!(image.and_then(|i| i.title.as_deref()), Some("B"));
    let input = feed.feed.textinput.as_ref();
    assert_eq!(
        input.and_then(|i| i.link.as_deref()),
        Some("http://e.com/b")
    );
    assert_eq!(input.and_then(|i| i.title.as_deref()), Some("B"));
    Ok(())
}
