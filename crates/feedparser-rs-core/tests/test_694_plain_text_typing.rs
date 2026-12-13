//! #694: values without markup are `text/plain` and are returned unescaped.

use feedparser_rs::{ParseOptions, Result, TextConstruct, TextType, parse, parse_with_options};

fn typed<'a>(
    value: Option<&'a str>,
    detail: Option<&TextConstruct>,
) -> (Option<&'a str>, Option<TextType>) {
    (value, detail.map(|d| d.content_type))
}

const fn plain(value: &str) -> (Option<&str>, Option<TextType>) {
    (Some(value), Some(TextType::Text))
}

#[test]
fn parse_rss_channel_title_with_ampersand_is_plain_text() -> Result<()> {
    let feed = parse(b"<rss version=\"2.0\"><channel><title>AT&amp;T</title></channel></rss>")?;
    assert_eq!(
        typed(feed.feed.title.as_deref(), feed.feed.title_detail.as_ref()),
        plain("AT&T")
    );
    Ok(())
}

#[test]
fn parse_rss_item_text_is_not_entity_escaped() -> Result<()> {
    let feed = parse(
        "<rss version=\"2.0\"><channel><item><title>A &gt; B</title><description>a\u{a0}b &amp; c</description></item></channel></rss>"
            .as_bytes(),
    )?;
    let e = &feed.entries[0];
    assert_eq!(
        typed(e.title.as_deref(), e.title_detail.as_ref()),
        plain("A > B")
    );
    assert_eq!(
        typed(e.summary.as_deref(), e.summary_detail.as_ref()),
        plain("a\u{a0}b & c")
    );
    Ok(())
}

#[test]
fn parse_rss10_title_with_ampersand_is_plain_text() -> Result<()> {
    let feed = parse(
        br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel><title>AT&amp;T</title></channel><item><title>R&amp;D</title></item></rdf:RDF>"#,
    )?;
    assert_eq!(feed.feed.title.as_deref(), Some("AT&T"));
    assert_eq!(feed.entries[0].title.as_deref(), Some("R&D"));
    Ok(())
}

#[test]
fn parse_rss_title_with_markup_stays_sanitized_html() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><item><title>&lt;b&gt;x&lt;/b&gt;&lt;script&gt;alert(1)&lt;/script&gt;</title></item></channel></rss>",
    )?;
    let e = &feed.entries[0];
    assert_eq!(
        typed(e.title.as_deref(), e.title_detail.as_ref()),
        (Some("<b>x</b>"), Some(TextType::Html))
    );
    Ok(())
}

#[test]
fn parse_atom_untyped_title_is_plain_text() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>AT&amp;T</title><entry><title>R&amp;D</title><summary>a &gt; b</summary></entry></feed>",
    )?;
    assert_eq!(
        typed(feed.feed.title.as_deref(), feed.feed.title_detail.as_ref()),
        plain("AT&T")
    );
    let e = &feed.entries[0];
    assert_eq!(
        typed(e.title.as_deref(), e.title_detail.as_ref()),
        plain("R&D")
    );
    assert_eq!(
        typed(e.summary.as_deref(), e.summary_detail.as_ref()),
        plain("a > b")
    );
    Ok(())
}

#[test]
fn parse_json_titles_and_summary_are_verbatim_plain_text() -> Result<()> {
    let feed = parse(
        br#"{"version":"https://jsonfeed.org/version/1.1","title":"A > B & <C>","items":[{"id":"1","title":"<D> & E","summary":"f < g & <h>"}]}"#,
    )?;
    assert_eq!(
        typed(feed.feed.title.as_deref(), feed.feed.title_detail.as_ref()),
        plain("A > B & <C>")
    );
    let e = &feed.entries[0];
    assert_eq!(
        typed(e.title.as_deref(), e.title_detail.as_ref()),
        plain("<D> & E")
    );
    assert_eq!(
        typed(e.summary.as_deref(), e.summary_detail.as_ref()),
        plain("f < g & <h>")
    );
    Ok(())
}

#[test]
fn parse_rss_copyright_is_plain_text() -> Result<()> {
    let feed =
        parse(b"<rss version=\"2.0\"><channel><copyright>AT&amp;T</copyright></channel></rss>")?;
    assert_eq!(
        typed(
            feed.feed.rights.as_deref(),
            feed.feed.rights_detail.as_ref()
        ),
        plain("AT&T")
    );
    Ok(())
}

#[test]
fn parse_image_and_textinput_text_is_not_escaped() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><image><url>http://a/i</url><title>AT&amp;T</title></image><textInput><title>R&amp;D</title><description>a &amp; b</description></textInput></channel></rss>",
    )?;
    assert_eq!(
        feed.feed.image.as_ref().and_then(|i| i.title.as_deref()),
        Some("AT&T")
    );
    let input = feed.feed.textinput.as_ref().expect("textinput");
    assert_eq!(input.title.as_deref(), Some("R&D"));
    assert_eq!(input.description.as_deref(), Some("a & b"));
    Ok(())
}

#[test]
fn parse_atom_source_title_is_not_escaped() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><source><title>AT&amp;T</title></source></entry></feed>",
    )?;
    let source = feed.entries[0].source.as_ref().expect("source");
    assert_eq!(source.title.as_deref(), Some("AT&T"));
    Ok(())
}

#[test]
fn parse_plain_values_are_verbatim_without_sanitization() -> Result<()> {
    let mut options = ParseOptions::default();
    options.sanitize_html = false;
    let feed = parse_with_options(
        b"<rss version=\"2.0\"><channel><title>AT&amp;T</title></channel></rss>",
        &options,
    )?;
    assert_eq!(
        typed(feed.feed.title.as_deref(), feed.feed.title_detail.as_ref()),
        plain("AT&T")
    );
    Ok(())
}
