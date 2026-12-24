//! Holdout acceptance tests for #739 and #768.

use feedparser_rs::{ParseOptions, Result, parse, parse_with_options};

fn rss_title(escaped: &str) -> String {
    format!("<rss version=\"2.0\"><channel><title>{escaped}</title></channel></rss>")
}

#[test]
fn parse_escapes_lookalike_in_the_feed_title() -> Result<()> {
    let feed = parse(rss_title("if a&lt;b then c=d &amp; e").as_bytes())?;
    assert_eq!(
        feed.feed.title.as_deref(),
        Some("if a&lt;b then c=d &amp; e")
    );
    let feed = parse(rss_title("List&lt;Style&gt;").as_bytes())?;
    assert_eq!(feed.feed.title.as_deref(), Some("List&lt;Style&gt;"));
    Ok(())
}

#[test]
fn parse_keeps_the_feed_title_verbatim_without_sanitizing() -> Result<()> {
    let options = ParseOptions::default().with_sanitize_html(false);
    let feed = parse_with_options(rss_title("List&lt;Style&gt;").as_bytes(), &options)?;
    assert_eq!(feed.feed.title.as_deref(), Some("List<Style>"));
    Ok(())
}

#[test]
fn parse_does_not_show_a_cut_frame_as_text_in_the_feed_title() -> Result<()> {
    let feed = parse(rss_title("see &lt;iframe src=\"//h/x").as_bytes())?;
    assert_eq!(feed.feed.title.as_deref(), Some("see "));
    Ok(())
}

#[test]
fn parse_resolves_urls_under_an_item_base() -> Result<()> {
    let xml = "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\
               <channel><item xml:base=\"http://example.net/p/\"><comments>c#top</comments>\
               <content:encoded><![CDATA[<a href=\"#fn1\">1</a><img src=\"/i.png\">]]>\
               </content:encoded></item></channel></rss>";
    let feed = parse(xml.as_bytes())?;
    let entry = &feed.entries[0];
    assert_eq!(
        entry.comments.as_deref(),
        Some("http://example.net/p/c#top")
    );
    let content = &entry.content[0].value;
    assert!(content.contains("href=\"#fn1\""), "{content}");
    assert!(
        content.contains("src=\"http://example.net/i.png\""),
        "{content}"
    );
    Ok(())
}

#[test]
fn parse_keeps_an_absolute_atom_id_and_resolves_a_contributor_uri() -> Result<()> {
    let xml = "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://example.net/\">\
               <entry><id>urn:uuid:1</id><contributor><name>n</name><uri>c</uri></contributor>\
               </entry></feed>";
    let feed = parse(xml.as_bytes())?;
    let entry = &feed.entries[0];
    assert_eq!(entry.id.as_deref(), Some("urn:uuid:1"));
    assert_eq!(
        entry.contributors[0].uri.as_deref(),
        Some("http://example.net/c")
    );
    Ok(())
}
