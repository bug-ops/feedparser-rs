//! Edge cases of recovery, nesting limits and self-closing elements.

use feedparser_rs::{
    ParseOptions, ParsedFeed, ParserLimits, Result, parse, parse_with_limits, parse_with_options,
};

const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:media="http://search.yahoo.com/mrss/" xmlns:georss="http://www.georss.org/georss" xmlns:gml="http://www.opengis.net/gml""#;

fn rss(channel: &str) -> String {
    format!(r#"<rss version="2.0" {NS}><channel>{channel}</channel></rss>"#)
}

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|e| e.title.as_deref().unwrap_or_default())
        .collect()
}

fn terms(feed: &ParsedFeed) -> Vec<&str> {
    feed.feed.tags.iter().map(|t| t.term.as_str()).collect()
}

#[test]
fn item_directly_inside_an_item_is_split_off_in_a_broken_document() -> Result<()> {
    let xml = rss("<item><title>A</title><item><title>B</title></item></item><foo>");
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo);
    assert_eq!(titles(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn input_truncated_inside_geometry_or_skipped_elements_terminates() -> Result<()> {
    let geometry = [
        "",
        "<gml:Point>",
        "<gml:Point><gml:pos>1 2",
        "<gml:LineString><gml:posList>1 2 3 4",
        "<gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>1 2",
        "<gml:Envelope>",
        "<gml:Envelope><gml:lowerCorner>1 2",
    ];
    let rss_inputs = geometry
        .iter()
        .map(|g| format!(r#"<rss version="2.0" {NS}><channel><item><georss:where>{g}"#));
    let atom_inputs = [
        r#"<link href="http://a/">"#,
        r#"<category term="a">"#,
        r#"<content src="http://a/">"#,
        r#"<source><link href="http://a/">"#,
    ]
    .iter()
    .map(|e| format!(r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>{e}"#));
    for xml in rss_inputs.chain(atom_inputs) {
        let feed = parse(xml.as_bytes())?;
        assert!(feed.bozo, "{xml}");
        assert_eq!(feed.entries.len(), 1, "{xml}");
    }
    let limits = ParserLimits::default().with_max_nesting_depth(4);
    let xml = r#"<rss version="2.0"><channel><item><x><y><z>"#;
    assert!(parse_with_limits(xml.as_bytes(), limits)?.bozo);
    Ok(())
}

#[test]
fn draining_a_failed_item_counts_nested_items() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(4);
    let xml = rss(
        "<item><title>A</title><x><y></y></x><item></item><link>http://leak/</link></item><item><title>B</title></item>",
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.link, None);
    // The failed item itself is dropped.
    assert_eq!(titles(&feed), ["B"]);
    Ok(())
}

#[test]
fn escaped_prefix_of_markup_is_cut_between_entities() -> Result<()> {
    let options = ParseOptions::default()
        .with_sanitize_html(false)
        .with_limits(ParserLimits::default().with_max_text_length(66));
    let xml = rss(&format!(
        "<item><description>{}<p>y</p></description></item>",
        "&lt;".repeat(64)
    ));
    let feed = parse_with_options(xml.as_bytes(), &options)?;
    assert!(feed.bozo);
    assert_eq!(feed.entries[0].summary, Some("&lt;".repeat(16)));
    Ok(())
}

#[test]
fn ampersand_before_a_non_name_is_bare() -> Result<()> {
    let xml = rss(r#"<item><enclosure url="http://e.x/?a=1&b c;" length="1" type="a/b"/></item>"#);
    let feed = parse(xml.as_bytes())?;
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Bare ampersand in attribute value")
    );
    Ok(())
}

#[test]
fn itunes_categories_in_paired_form_keep_following_siblings() -> Result<()> {
    let xml = rss(
        r#"<itunes:category text="A"><foo/><bar></bar><itunes:category text="B"></itunes:category><itunes:category text="C"></itunes:category></itunes:category><itunes:category><foo></foo><itunes:category text="D"></itunes:category></itunes:category><itunes:category text="E"/><title>T</title>"#,
    );
    let feed = parse(xml.as_bytes())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(terms(&feed), ["A", "B", "C", "D", "E"]);
    assert_eq!(feed.feed.title.as_deref(), Some("T"));
    let categories: Vec<(&str, Option<&str>)> = feed
        .feed
        .itunes
        .iter()
        .flat_map(|i| &i.categories)
        .map(|c| (c.text.as_str(), c.subcategory.as_deref()))
        .collect();
    assert_eq!(categories, [("A", Some("B")), ("D", None), ("E", None)]);
    Ok(())
}

#[test]
fn over_deep_paired_category_is_skipped_up_to_its_own_end() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(4);
    let xml = rss(
        r#"<itunes:category text="A"><itunes:category text="B"><itunes:category text="C"><x></x></itunes:category></itunes:category></itunes:category><itunes:category text="D"/>"#,
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert_eq!(terms(&feed), ["A", "B", "D"]);
    Ok(())
}

#[test]
fn subcategories_stop_at_max_tags() -> Result<()> {
    let limits = ParserLimits::default().with_max_tags(2);
    let xml = rss(
        r#"<itunes:category text="A"><itunes:category text="B"/><itunes:category text="C"/><itunes:category text="D"/></itunes:category>"#,
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert_eq!(terms(&feed), ["A", "B"]);
    Ok(())
}

#[test]
fn feed_level_media_elements_consume_only_themselves() -> Result<()> {
    let inner = "<title>inner</title>";
    for element in ["thumbnail", "content", "rating", "unknown"] {
        for media in [
            format!(r#"<media:{element} url="http://e.x/"/>"#),
            format!(r#"<media:{element} url="http://e.x/"><x>{inner}</x></media:{element}>"#),
        ] {
            let xml = rss(&format!("{media}<title>T</title>"));
            let feed = parse(xml.as_bytes())?;
            assert!(!feed.bozo, "{xml}: {:?}", feed.bozo_exception);
            assert_eq!(feed.feed.title.as_deref(), Some("T"), "{xml}");
        }
    }
    Ok(())
}

#[test]
fn media_group_in_both_forms_keeps_following_siblings() -> Result<()> {
    for (group, contents) in [
        ("<media:group/>", 0),
        (
            r#"<media:group><media:content url="http://e.x/"/></media:group>"#,
            1,
        ),
    ] {
        let xml = rss(&format!("<item>{group}<title>T</title></item>"));
        let feed = parse(xml.as_bytes())?;
        assert!(!feed.bozo, "{xml}: {:?}", feed.bozo_exception);
        assert_eq!(titles(&feed), ["T"], "{xml}");
        assert_eq!(feed.entries[0].media_content.len(), contents, "{xml}");
    }
    Ok(())
}
