//! Acceptance tests for #788: `xml:base` below the XHTML wrapper applies to the links inside.

use feedparser_rs::{ParseOptions, ParsedFeed, Result, parse, parse_with_options};

const XHTML: &str = "http://www.w3.org/1999/xhtml";

fn atom_doc(root_base: &str, inner: &str) -> String {
    format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"{root_base}><entry>\
         <content type=\"xhtml\"><div xmlns=\"{XHTML}\">{inner}</div></content></entry></feed>"
    )
}

fn atom(inner: &str) -> String {
    atom_doc(" xml:base=\"http://root.org/\"", inner)
}

fn content(feed: &ParsedFeed) -> &str {
    &feed.entries[0].content[0].value
}

fn parsed_content(xml: &str) -> Result<String> {
    Ok(content(&parse(xml.as_bytes())?).to_string())
}

#[track_caller]
fn assert_attr(value: &str, name: &str, url: &str) {
    assert!(
        value.contains(&format!("{name}=\"{url}\"")),
        "{name}={url}: {value}"
    );
}

#[test]
fn parse_resolves_an_atom_xhtml_link_under_an_inner_base() -> Result<()> {
    let out = parsed_content(&atom(
        "<p xml:base=\"http://inner.org/\"><a href=\"p\">x</a></p>",
    ))?;
    assert_attr(&out, "href", "http://inner.org/p");
    Ok(())
}

#[test]
fn parse_resolves_an_rss_description_with_child_markup_under_an_inner_base() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\" xml:base=\"http://root.org/\"><channel><item><description>\
          <div xml:base=\"http://inner.org/\"><a href=\"p\">x</a></div>\
          </description></item></channel></rss>",
    )?;
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert_attr(summary, "href", "http://inner.org/p");
    Ok(())
}

#[test]
fn parse_combines_nested_bases_and_restores_the_outer_one_for_siblings() -> Result<()> {
    let out = parsed_content(&atom(
        "<div xml:base=\"http://a.org/x/\"><p xml:base=\"y/\"><a href=\"n\">1</a></p>\
         <p><a href=\"s\">2</a></p></div><p><a href=\"o\">3</a></p>",
    ))?;
    assert_attr(&out, "href", "http://a.org/x/y/n");
    assert_attr(&out, "href", "http://a.org/x/s");
    assert_attr(&out, "href", "http://root.org/o");
    Ok(())
}

#[test]
fn parse_applies_a_wrapper_base_once() -> Result<()> {
    let out = parsed_content(&format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/\"><entry>\
         <content type=\"xhtml\"><div xmlns=\"{XHTML}\" xml:base=\"sub/\">\
         <p xml:base=\"deep/\"><a href=\"p\">x</a></p></div></content></entry></feed>"
    ))?;
    assert_attr(&out, "href", "http://root.org/sub/deep/p");
    Ok(())
}

#[test]
fn parse_resolves_src_and_cite_under_an_inner_base() -> Result<()> {
    let out = parsed_content(&atom(
        "<div xml:base=\"http://inner.org/\"><img src=\"i.png\"/>\
         <blockquote cite=\"c\">q</blockquote></div>",
    ))?;
    assert_attr(&out, "src", "http://inner.org/i.png");
    assert_attr(&out, "cite", "http://inner.org/c");
    Ok(())
}

#[test]
fn parse_applies_the_base_of_a_void_element_to_itself_only() -> Result<()> {
    let out = parsed_content(&atom(
        "<img xml:base=\"http://inner.org/\" src=\"i.png\"/><a href=\"p\">x</a>",
    ))?;
    assert_attr(&out, "src", "http://inner.org/i.png");
    assert_attr(&out, "href", "http://root.org/p");
    Ok(())
}

#[test]
fn parse_applies_an_absolute_inner_base_without_an_outer_base() -> Result<()> {
    let out = parsed_content(&atom_doc(
        "",
        "<p xml:base=\"http://inner.org/\"><a href=\"p\">x</a></p>",
    ))?;
    assert_attr(&out, "href", "http://inner.org/p");
    Ok(())
}

#[test]
fn parse_escapes_a_resolved_link_and_decodes_the_source_attribute() -> Result<()> {
    // Critic/architect M1.
    let out = parsed_content(&atom(
        "<p xml:base=\"http://inner.org/o'x/\"><a href='p?a=1&amp;b=2'>x</a></p>",
    ))?;
    assert_attr(&out, "href", "http://inner.org/o'x/p?a=1&amp;b=2");
    Ok(())
}

#[test]
fn parse_decodes_an_inner_base_before_resolving() -> Result<()> {
    let out = parsed_content(&atom(
        "<p xml:base=\"http://inner.org/x&amp;y/\"><a href=\"p\">x</a></p>",
    ))?;
    assert_attr(&out, "href", "http://inner.org/x&amp;y/p");
    Ok(())
}

#[test]
fn parse_keeps_a_fragment_link_under_an_inner_base() -> Result<()> {
    let out = parsed_content(&atom(
        "<p xml:base=\"http://inner.org/\"><a href=\"#f\">x</a><a href=\"p\">y</a></p>",
    ))?;
    assert_attr(&out, "href", "#f");
    assert_attr(&out, "href", "http://inner.org/p");
    Ok(())
}

#[test]
fn parse_ignores_an_unsafe_inner_base() -> Result<()> {
    // Regression guard: the outer base stays in effect.
    let long = format!("http://inner.org/{}/", "a".repeat(600));
    for base in ["javascript:alert(1)", "ftp://inner.org/", long.as_str()] {
        let out = parsed_content(&atom(&format!(
            "<p xml:base=\"{base}\"><a href=\"p\">x</a></p>"
        )))?;
        assert_attr(&out, "href", "http://root.org/p");
    }
    Ok(())
}

#[test]
fn parse_keeps_links_verbatim_when_resolution_or_sanitizing_is_off() -> Result<()> {
    // Regression guard.
    let xml = atom("<p xml:base=\"http://inner.org/\"><a href=\"p\">x</a></p>");
    for options in [
        ParseOptions::default().with_resolve_relative_uris(false),
        ParseOptions::default().with_sanitize_html(false),
    ] {
        let feed = parse_with_options(xml.as_bytes(), &options)?;
        let out = content(&feed);
        assert!(out.contains("href=\"p\""), "{out}");
    }
    Ok(())
}
