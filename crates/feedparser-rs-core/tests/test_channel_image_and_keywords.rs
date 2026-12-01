//! A channel `<image>` without a URL does not affect the rest of the feed (#584),
//! and `itunes.keywords` respects `max_tags`.

use feedparser_rs::{ParserLimits, Result, parse, parse_with_limits};

const URL_LESS_IMAGES: &[&str] = &[
    "<image/>",
    "<image></image>",
    "<image> </image>",
    "<image><title>logo</title></image>",
    "<image><url></url><link>http://a.example/</link><width>1</width></image>",
];

const ITEMS: &str = "<item><title>a</title></item><item><title>b</title></item>";

#[test]
fn test_channel_image_without_url_keeps_the_rest_of_the_feed() -> Result<()> {
    for image in URL_LESS_IMAGES {
        for channel in [
            format!("{image}<title>T</title>{ITEMS}"),
            format!("<title>T</title>{image}{ITEMS}"),
            format!("<title>T</title>{ITEMS}{image}<language>en</language>"),
        ] {
            let data = format!(r#"<rss version="2.0"><channel>{channel}</channel></rss>"#);
            let feed = parse(data.as_bytes())?;
            assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
            assert_eq!(feed.feed.title.as_deref(), Some("T"), "{data}");
            assert!(feed.feed.image.is_none(), "{data}");
            assert_eq!(feed.entries.len(), 2, "{data}");
        }
    }
    Ok(())
}

#[test]
fn test_url_less_image_keeps_an_earlier_image() -> Result<()> {
    let data = format!(
        r#"<rss version="2.0"><channel><image><url>http://a.example/i.png</url></image><image></image>{ITEMS}</channel></rss>"#
    );
    let feed = parse(data.as_bytes())?;
    let url = feed.feed.image.as_ref().map(|i| i.url.as_str());
    assert_eq!(url, Some("http://a.example/i.png"));
    assert_eq!(feed.entries.len(), 2);
    Ok(())
}

#[test]
fn test_rss10_image_without_url_keeps_items() -> Result<()> {
    for image in URL_LESS_IMAGES {
        let data = format!(
            r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel><title>T</title></channel>{image}{ITEMS}</rdf:RDF>"#
        );
        let feed = parse(data.as_bytes())?;
        assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
        assert_eq!(feed.entries.len(), 2, "{data}");
    }
    Ok(())
}

#[test]
fn test_itunes_keywords_respect_max_tags() -> Result<()> {
    let ns = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd""#;
    let keywords = "<itunes:keywords>a, ,b,c</itunes:keywords>";
    let limits = ParserLimits {
        max_tags: 2,
        ..ParserLimits::default()
    };
    for data in [
        format!(r#"<rss version="2.0" {ns}><channel>{keywords}</channel></rss>"#),
        format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {ns}>{keywords}</feed>"#),
    ] {
        let feed = parse_with_limits(data.as_bytes(), limits)?;
        let kept = feed.feed.itunes.as_ref().map(|i| i.keywords.as_slice());
        assert_eq!(
            kept,
            Some(["a".to_string(), "b".to_string()].as_slice()),
            "{data}"
        );
    }
    Ok(())
}
