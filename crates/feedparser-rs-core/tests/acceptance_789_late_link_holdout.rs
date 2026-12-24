//! Holdout acceptance tests for #789.

use feedparser_rs::{Result, parse};

#[test]
fn parse_resolves_items_on_both_sides_of_a_late_channel_link() -> Result<()> {
    let item = |n: u8| {
        format!(
            "<item><title>t{n}</title><link>l{n}</link>\
             <content:encoded>&lt;img src=\"i{n}\"&gt;</content:encoded></item>"
        )
    };
    let xml = format!(
        "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\
         <channel>{}<link>http://late.org/d/</link>{}</channel></rss>",
        item(1),
        item(2)
    );
    let feed = parse(xml.as_bytes())?;
    assert_eq!(feed.entries.len(), 2);
    for (entry, n) in feed.entries.iter().zip(1..) {
        assert_eq!(
            entry.link.as_deref(),
            Some(format!("http://late.org/d/l{n}").as_str())
        );
        let content = &entry.content[0].value;
        assert!(
            content.contains(&format!("http://late.org/d/i{n}")),
            "{content}"
        );
    }
    assert!(!feed.bozo);
    Ok(())
}
