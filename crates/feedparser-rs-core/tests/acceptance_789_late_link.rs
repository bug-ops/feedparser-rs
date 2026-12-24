//! Acceptance tests for #789: element order does not change how item links resolve.

use feedparser_rs::{Entry, Result, parse};

const NS: &str = "xmlns:wfw=\"http://wellformedweb.org/CommentAPI/\"";

const ITEM: &str = "<item><guid isPermaLink=\"true\">g/1</guid><link>l</link>\
    <comments>c</comments><wfw:commentRss>w</wfw:commentRss>\
    <enclosure url=\"e.mp3\" length=\"1\" type=\"audio/mpeg\"/>\
    <description>&lt;a href=\"d\"&gt;x&lt;/a&gt;</description></item>";

const CHANNEL_LINK: &str = "<link>http://late.org/</link>";

fn rss(channel: &str) -> String {
    format!("<rss version=\"2.0\" {NS}><channel>{channel}</channel></rss>")
}

fn resolved(entry: &Entry) -> Vec<Option<String>> {
    vec![
        entry.link.as_ref().map(ToString::to_string),
        Some(entry.id.as_deref().unwrap_or_default().to_string()),
        entry.enclosures.first().map(|e| e.url.to_string()),
        entry.comments.as_ref().map(ToString::to_string),
        entry.wfw_comment_rss.as_ref().map(ToString::to_string),
        entry.summary.clone(),
        entry
            .summary_detail
            .as_ref()
            .and_then(|d| d.base.as_ref().map(ToString::to_string)),
    ]
}

fn first_entry(xml: &str) -> Result<Vec<Option<String>>> {
    Ok(resolved(&parse(xml.as_bytes())?.entries[0]))
}

#[test]
fn parse_resolves_an_item_before_the_channel_link_like_one_after_it() -> Result<()> {
    let last = first_entry(&rss(&format!("{ITEM}{CHANNEL_LINK}")))?;
    let first = first_entry(&rss(&format!("{CHANNEL_LINK}{ITEM}")))?;
    assert_eq!(last, first);
    assert_eq!(last[0].as_deref(), Some("http://late.org/l"));
    assert_eq!(last[2].as_deref(), Some("http://late.org/e.mp3"));
    Ok(())
}

#[test]
fn parse_resolves_a_permalink_guid_of_an_item_before_the_channel_link() -> Result<()> {
    let item = "<item><guid isPermaLink=\"true\">g/1</guid></item>";
    let last = parse(rss(&format!("{item}{CHANNEL_LINK}")).as_bytes())?;
    let first = parse(rss(&format!("{CHANNEL_LINK}{item}")).as_bytes())?;
    assert_eq!(last.entries[0].link, first.entries[0].link);
    assert_eq!(last.entries[0].id, first.entries[0].id);
    Ok(())
}

#[test]
fn parse_keeps_an_items_own_base_over_a_late_channel_link() -> Result<()> {
    let item = "<item xml:base=\"http://own.org/\"><link>l</link></item>\
                <item><link>m</link></item>";
    let feed = parse(rss(&format!("{item}{CHANNEL_LINK}")).as_bytes())?;
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://own.org/l"));
    assert_eq!(feed.entries[1].link.as_deref(), Some("http://late.org/m"));
    Ok(())
}

#[test]
fn parse_with_a_document_base_gives_the_same_result_in_either_order() -> Result<()> {
    // Regression guard: the document base wins over the channel link for items.
    let doc = |channel: &str| {
        format!(
            "<rss version=\"2.0\" {NS} xml:base=\"http://doc.org/\">\
             <channel>{channel}</channel></rss>"
        )
    };
    assert_eq!(
        first_entry(&doc(&format!("{ITEM}{CHANNEL_LINK}")))?,
        first_entry(&doc(&format!("{CHANNEL_LINK}{ITEM}")))?
    );
    Ok(())
}

#[test]
fn parse_resolves_a_late_link_in_a_document_that_resynchronises() -> Result<()> {
    let items = "<item><link>l</link></item><item><link>m</link></item>";
    let xml = rss(&format!("<title>T</title><foo>{items}{CHANNEL_LINK}"));
    let feed = parse(xml.as_bytes())?;
    let links: Vec<Option<&str>> = feed.entries.iter().map(|e| e.link.as_deref()).collect();
    assert_eq!(
        links,
        [Some("http://late.org/l"), Some("http://late.org/m")]
    );
    assert!(feed.bozo);
    Ok(())
}
