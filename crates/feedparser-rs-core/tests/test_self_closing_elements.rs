//! A self-closing element has no content, so it must not consume what follows it
//! (#582, #583).

use feedparser_rs::{Result, parse};

const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:media="http://search.yahoo.com/mrss/" xmlns:georss="http://www.georss.org/georss" xmlns:slash="http://purl.org/rss/1.0/modules/slash/" xmlns:wfw="http://wellformedweb.org/CommentAPI/" xmlns:creativeCommons="http://backend.userland.com/creativeCommonsRssModule""#;

/// Elements whose RSS 2.0 item handlers read text.
const TEXT_ELEMENTS: &[&str] = &[
    "title",
    "link",
    "description",
    "guid",
    "pubDate",
    "author",
    "category",
    "comments",
    "license",
    "creativeCommons:license",
    "itunes:title",
    "itunes:author",
    "itunes:subtitle",
    "itunes:summary",
    "itunes:duration",
    "itunes:explicit",
    "itunes:episode",
    "itunes:season",
    "itunes:episodeType",
    "dc:title",
    "dc:creator",
    "content:encoded",
    "georss:point",
    "slash:section",
    "wfw:commentRss",
    "source",
    "media:keywords",
    "media:text",
    "media:category",
];

fn rss20(item: &str) -> String {
    format!(
        r#"<rss version="2.0" {NS}><channel><item>{item}</item><item><title>b</title></item></channel></rss>"#
    )
}

/// Asserts that the elements following `payload` inside the item, and the next item,
/// are still read.
fn assert_siblings_survive(payload: &str) -> Result<()> {
    let data = rss20(&format!(
        "{payload}<slash:comments>7</slash:comments><title>a</title>"
    ));
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
    assert_eq!(feed.entries.len(), 2, "{data}");
    assert_eq!(feed.entries[0].slash_comments, Some(7), "{data}");
    assert_eq!(feed.entries[0].title.as_deref(), Some("a"), "{data}");
    assert_eq!(feed.entries[1].title.as_deref(), Some("b"), "{data}");
    Ok(())
}

#[test]
fn test_self_closing_item_elements_keep_following_siblings() -> Result<()> {
    for name in TEXT_ELEMENTS {
        assert_siblings_survive(&format!("<{name}/>"))?;
        assert_siblings_survive(&format!(r#"<{name} url="http://a.example/x"/>"#))?;
    }
    Ok(())
}

#[test]
fn test_self_closing_media_elements_inside_group_keep_following_siblings() -> Result<()> {
    for name in ["media:keywords", "media:text", "media:category"] {
        let data = rss20(&format!(
            "<media:group><{name}/><media:rating>r</media:rating></media:group><title>a</title>"
        ));
        let feed = parse(data.as_bytes())?;
        let entry = &feed.entries[0];
        let rating = entry.media_rating.as_ref().map(|r| r.content.as_str());
        assert_eq!(rating, Some("r"), "{data}");
        assert_eq!(entry.title.as_deref(), Some("a"), "{data}");
        assert_eq!(feed.entries.len(), 2, "{data}");
    }
    Ok(())
}

/// Elements, with the attributes under which their two empty forms are compared.
const EMPTY_FORMS: &[(&str, &str)] = &[
    ("title", ""),
    ("link", ""),
    ("description", ""),
    ("guid", ""),
    ("guid", r#" isPermaLink="false""#),
    ("pubDate", ""),
    ("author", ""),
    ("category", ""),
    ("category", r#" domain="d""#),
    ("comments", ""),
    ("source", r#" url="http://a.example/feed""#),
    ("license", ""),
    ("creativeCommons:license", ""),
    ("itunes:title", ""),
    ("itunes:author", ""),
    ("itunes:subtitle", ""),
    ("itunes:summary", ""),
    ("itunes:duration", ""),
    ("itunes:explicit", ""),
    ("itunes:episode", ""),
    ("itunes:season", ""),
    ("itunes:episodeType", ""),
    ("dc:creator", ""),
    ("dc:date", ""),
    ("dc:subject", ""),
    ("dc:rights", ""),
    ("dc:title", ""),
    ("dc:description", ""),
    ("dc:identifier", ""),
    ("dc:contributor", ""),
    ("content:encoded", ""),
    ("georss:point", ""),
    ("slash:section", ""),
    ("wfw:commentRss", ""),
    ("media:keywords", ""),
    ("media:category", ""),
    ("media:text", ""),
    ("media:title", ""),
    ("media:description", ""),
    ("media:rating", ""),
    ("media:credit", ""),
    ("media:copyright", r#" url="http://a.example/c""#),
];

#[test]
fn test_both_empty_forms_give_the_same_item() -> Result<()> {
    let parse_item = |element: &str| -> Result<String> {
        let data = rss20(&format!(
            "<guid>g</guid>{element}<slash:comments>7</slash:comments>"
        ));
        let feed = parse(data.as_bytes())?;
        assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
        assert_eq!(feed.entries.len(), 2, "{data}");
        assert_eq!(feed.entries[0].slash_comments, Some(7), "{data}");
        Ok(format!("{:?}", feed.entries[0]))
    };
    for (name, attributes) in EMPTY_FORMS {
        assert_eq!(
            parse_item(&format!("<{name}{attributes}/>"))?,
            parse_item(&format!("<{name}{attributes}></{name}>"))?,
            "{name}{attributes}"
        );
    }
    Ok(())
}

#[test]
fn test_self_closing_source_keeps_its_url() -> Result<()> {
    let data = rss20(r#"<source url="http://a.example/feed"/><title>a</title>"#);
    let feed = parse(data.as_bytes())?;
    let source = feed.entries[0].source.as_ref();
    assert_eq!(
        source.and_then(|s| s.href.as_deref()),
        Some("http://a.example/feed")
    );
    assert_eq!(source.and_then(|s| s.title.as_deref()), None);
    assert_eq!(feed.entries[0].title.as_deref(), Some("a"));
    Ok(())
}

#[test]
fn test_unknown_entity_in_rss_media_keywords_sets_bozo() -> Result<()> {
    let feed = parse(rss20("<media:keywords>&nosuch;</media:keywords>").as_bytes())?;
    assert!(feed.bozo);
    Ok(())
}

#[test]
fn test_self_closing_rss10_channel_keeps_items() -> Result<()> {
    let data = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
<channel rdf:about="http://a.example/"/><item><title>a</title></item><item><title>b</title></item></rdf:RDF>"#;
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(feed.feed.id.as_deref(), Some("http://a.example/"));
    assert_eq!(feed.entries.len(), 2);
    Ok(())
}
