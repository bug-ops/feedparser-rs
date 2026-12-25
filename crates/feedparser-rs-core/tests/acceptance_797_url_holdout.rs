//! Holdout acceptance tests for #797.

#![cfg(feature = "serde")]

use feedparser_rs::{Enclosure, Link, Url};

#[test]
fn url_deserialized_inside_a_result_type_is_checked() -> Result<(), serde_json::Error> {
    let mut link = Link::default();
    link.href = Url::new("http://e.org/");
    let json = serde_json::to_string(&link)?.replace("http://e.org/", "javascript:x");
    let back: Link = serde_json::from_str(&json)?;
    assert_eq!(back.href.as_str(), "");

    let urls: Vec<Option<Url>> = serde_json::from_str("[\"about:blank\", \"ftp://e.org/\"]")?;
    let urls: Vec<&str> = urls.iter().flatten().map(Url::as_str).collect();
    assert_eq!(urls, ["", "ftp://e.org/"]);
    Ok(())
}

#[test]
fn url_new_checks_an_enclosure_url() {
    let enclosure = Enclosure::new(Url::new("file-not:x"));
    assert!(enclosure.url.is_empty());
}
