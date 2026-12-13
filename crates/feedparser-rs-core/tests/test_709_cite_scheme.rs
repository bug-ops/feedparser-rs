//! #709: `cite` URLs obey the same scheme allow-list as `href`.

use feedparser_rs::{Result, parse};

fn summary(html: &str) -> Result<String> {
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><description><![CDATA[{html}]]></description></item></channel></rss>"
    );
    Ok(parse(xml.as_bytes())?.entries[0]
        .summary
        .clone()
        .unwrap_or_default())
}

#[test]
fn parse_script_cite_is_removed_from_quoting_elements() -> Result<()> {
    for tag in ["blockquote", "q", "ins", "del"] {
        for url in ["javascript:alert(1)", "data:text/html,x"] {
            let out = summary(&format!("<{tag} cite=\"{url}\">a</{tag}>"))?;
            assert!(!out.contains("cite="), "{tag} {url}: {out}");
        }
    }
    Ok(())
}

#[test]
fn parse_http_cite_is_kept() -> Result<()> {
    let out = summary("<blockquote cite=\"http://a/1\">a</blockquote>")?;
    assert!(out.contains("cite=\"http://a/1\""), "{out}");
    Ok(())
}
