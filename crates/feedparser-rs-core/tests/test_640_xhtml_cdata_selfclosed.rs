//! #640: CDATA and self-closed elements inside xhtml constructs.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::entry;
use feedparser_rs::Result;

fn content_value(xhtml: &str) -> Result<String> {
    let feed = entry(&format!(r#"<content type="xhtml">{xhtml}</content>"#))?;
    assert!(!feed.bozo, "{xhtml}");
    Ok(feed.entries[0]
        .content
        .first()
        .map_or_else(String::new, |c| c.value.clone()))
}

#[test]
fn cdata_is_kept_as_escaped_text() -> Result<()> {
    assert_eq!(
        content_value("<div>a<![CDATA[c & d]]>b</div>")?,
        "ac &amp; db"
    );
    assert_eq!(
        content_value("<div>a<![CDATA[<b>bold</b>]]>z</div>")?,
        "a&lt;b&gt;bold&lt;/b&gt;z"
    );
    Ok(())
}

#[test]
fn self_closed_non_void_element_stays_empty() -> Result<()> {
    assert_eq!(content_value("<div>a<span/>b</div>")?, "a<span></span>b");
    Ok(())
}

#[test]
fn self_closed_void_element_is_written_once() -> Result<()> {
    let value = content_value(r#"<div>a<br/>b<img src="x"/>c</div>"#)?;
    assert!(
        !value.contains("</br>") && !value.contains("</img>"),
        "{value}"
    );
    assert!(value.contains("<br>") && value.contains("<img"), "{value}");
    Ok(())
}

#[test]
fn summary_and_title_follow_the_same_rules() -> Result<()> {
    let feed = entry(
        r#"<summary type="xhtml"><div>a<![CDATA[c & d]]>b<span/>e</div></summary><title type="xhtml"><div>a<![CDATA[c & d]]>b<span/>e</div></title>"#,
    )?;
    assert!(!feed.bozo);
    assert_eq!(
        feed.entries[0].summary.as_deref(),
        Some("ac &amp; db<span></span>e")
    );
    assert_eq!(
        feed.entries[0]
            .title_detail
            .as_ref()
            .map(|t| t.value.as_str()),
        Some("ac &amp; db<span></span>e")
    );
    Ok(())
}
