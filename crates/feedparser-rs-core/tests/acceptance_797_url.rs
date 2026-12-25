//! Acceptance tests for #797: a `Url` never holds a disallowed scheme, and parse results do
//! not change. Uses only the API that exists before the change.

use feedparser_rs::{Result, Url, parse};

const BAD: &[&str] = &[
    "javascript:alert(1)",
    "JavaScript:x",
    " \tjava\nscript:x",
    "data:text/html,x",
    "vbscript:x",
];

const UNCHANGED: &[&str] = &[
    "",
    "p/q?a=b#c",
    "/abs",
    "//host/x",
    "#frag",
    "http://example.com/",
    "HTTPS://example.com/",
    "mailto:a@example.com",
    "tel:+1",
    "magnet:?xt=urn",
    "1:not-a-scheme",
    "a b:c",
];

#[test]
fn url_new_and_from_store_an_unacceptable_scheme_as_empty() {
    for &value in BAD {
        assert_eq!(Url::new(value).as_str(), "", "{value:?}");
        assert_eq!(Url::from(value).as_str(), "", "{value:?}");
        assert_eq!(Url::from(value.to_string()).as_str(), "", "{value:?}");
    }
}

#[test]
fn url_new_keeps_every_other_value_unchanged() {
    // Regression guard.
    for &value in UNCHANGED {
        assert_eq!(Url::new(value).as_str(), value);
    }
}

#[cfg(feature = "serde")]
#[test]
fn url_deserialize_applies_the_scheme_check_and_serialize_stays_a_string()
-> std::result::Result<(), serde_json::Error> {
    for &value in BAD {
        let json = serde_json::to_string(value)?;
        let url: Url = serde_json::from_str(&json)?;
        assert_eq!(url.as_str(), "", "{value:?}");
    }
    for &value in UNCHANGED {
        let json = serde_json::to_string(value)?;
        let url: Url = serde_json::from_str(&json)?;
        assert_eq!(serde_json::to_string(&url)?, json);
    }
    Ok(())
}

#[test]
fn parse_does_not_turn_a_rejected_link_into_the_base_url() -> Result<()> {
    // Regression guard for the blanked-then-resolved hazard.
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/\">\
          <link href=\"javascript:x\"/><icon>javascript:x</icon><entry>\
          <link rel=\"enclosure\" href=\"javascript:x\"/></entry></feed>",
    )?;
    assert_ne!(
        feed.feed.link.as_ref().map(ToString::to_string).as_deref(),
        Some("http://root.org/")
    );
    assert!(
        feed.feed
            .links
            .iter()
            .all(|l| l.href.as_str() != "http://root.org/")
    );
    assert!(feed.entries[0].enclosures.iter().all(|e| e.url.is_empty()));
    Ok(())
}

#[test]
fn parse_keeps_the_title_of_an_image_with_a_rejected_url() -> Result<()> {
    // Regression guard: `read_image` tests the raw text.
    let feed = parse(
        b"<rss version=\"2.0\"><channel><image><url>javascript:x</url>\
          <title>T</title></image></channel></rss>",
    )?;
    let image = feed.feed.image.as_ref();
    assert_eq!(image.map(|i| i.url.as_str()), Some(""));
    assert_eq!(image.and_then(|i| i.title.as_deref()), Some("T"));
    Ok(())
}
