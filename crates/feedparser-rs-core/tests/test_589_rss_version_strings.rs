//! #589: `<rss version="0.90">` and a versionless `<rss>` report the generic version `"rss"`.

use feedparser_rs::{Result, detect_format, parse};

const BODY: &str = "<channel><title>T</title><item><title>a</title></item></channel>";

#[test]
fn rss_090_and_versionless_report_generic_rss() -> Result<()> {
    for root in [r#"<rss version="0.90">"#, "<rss>"] {
        let xml = format!("{root}{BODY}</rss>");
        assert_eq!(detect_format(xml.as_bytes()).as_str(), "rss", "{root}");
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.version.as_str(), "rss", "{root}");
        assert!(!feed.bozo, "{root}: {:?}", feed.bozo_exception);
        assert_eq!(feed.entries.len(), 1, "{root}");
    }
    Ok(())
}

#[test]
fn rdf_netscape_namespace_keeps_rss090() -> Result<()> {
    let xml = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://my.netscape.com/rdf/simple/0.9/"><channel><title>T</title></channel><item><title>a</title></item></rdf:RDF>"#;
    assert_eq!(parse(xml.as_bytes())?.version.as_str(), "rss090");
    Ok(())
}
