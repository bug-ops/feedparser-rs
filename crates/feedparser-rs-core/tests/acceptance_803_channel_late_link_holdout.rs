//! Holdout tests for #803.

use feedparser_rs::{Result, parse};

#[test]
fn parse_resolves_channel_fields_on_both_sides_of_a_late_link() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><title>t</title>\
          <textInput xml:base=\"form/\"><title>s</title><link>go</link></textInput>\
          <item><link>early</link></item>\
          <docs xml:base=\"help/\">d</docs>\
          <link>http://l.org/sub/</link>\
          <image><url>i.png</url><link>il</link></image>\
          </channel></rss>",
    )?;
    let meta = &feed.feed;
    assert_eq!(meta.docs.as_deref(), Some("http://l.org/sub/help/d"));
    assert_eq!(
        meta.textinput.as_ref().and_then(|t| t.link.as_deref()),
        Some("http://l.org/sub/form/go")
    );
    let image = meta.image.as_ref();
    assert_eq!(
        image.map(|i| i.url.as_str()),
        Some("http://l.org/sub/i.png")
    );
    assert_eq!(meta.link.as_deref(), Some("http://l.org/sub/"));
    assert_eq!(
        feed.entries[0].link.as_deref(),
        Some("http://l.org/sub/early")
    );
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}
