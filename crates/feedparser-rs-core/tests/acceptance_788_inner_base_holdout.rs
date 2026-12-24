//! Holdout acceptance tests for #788.

use feedparser_rs::{Result, parse};

#[track_caller]
fn assert_attr(value: &str, name: &str, url: &str) {
    assert!(
        value.contains(&format!("{name}=\"{url}\"")),
        "{name}={url}: {value}"
    );
}

#[test]
fn parse_applies_an_inner_base_in_an_xhtml_summary() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/d/\"><entry>\
          <summary type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\">\
          <ul xml:base='../e/'><li><a href=\"p\">1</a><q cite=\"c\">q</q></li></ul>\
          <a href=\"o\">2</a></div></summary></entry></feed>",
    )?;
    let out = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert_attr(out, "href", "http://root.org/e/p");
    assert_attr(out, "cite", "http://root.org/e/c");
    assert_attr(out, "href", "http://root.org/d/o");
    Ok(())
}

#[test]
fn parse_restores_the_outer_base_after_two_same_named_elements() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/\"><entry>\
          <content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\">\
          <div xml:base=\"http://inner.org/\"><div><a href=\"n\">1</a></div>\
          <a href=\"m\">2</a></div><a href=\"o\">3</a></div></content></entry></feed>",
    )?;
    let out = &feed.entries[0].content[0].value;
    assert_attr(out, "href", "http://inner.org/n");
    assert_attr(out, "href", "http://inner.org/m");
    assert_attr(out, "href", "http://root.org/o");
    Ok(())
}
