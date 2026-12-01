//! Regression tests for unresolved-entity bozo (#588), root `xml:lang` (#587),
//! self-closing entries (#586) and empty item elements (#585).

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

type Document = fn(&str) -> Result<ParsedFeed>;

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>{channel}</channel></rss>"#
        )
        .as_bytes(),
    )
}

fn atom(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:media="http://search.yahoo.com/mrss/">{body}</feed>"#
        )
        .as_bytes(),
    )
}

fn rdf(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<rdf:RDF xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><channel><title>T</title></channel>{body}</rdf:RDF>"#
        )
        .as_bytes(),
    )
}

#[test]
fn unresolved_entity_in_atom_text_constructs_sets_bozo() -> Result<()> {
    for element in ["title", "subtitle", "summary", "content", "rights"] {
        for attrs in ["", r#" type="html""#, r#" type="xhtml""#] {
            let value = if attrs.contains("xhtml") {
                "<div>a &bogus; b</div>"
            } else {
                "a &bogus; b"
            };
            let node = format!("<{element}{attrs}>{value}</{element}>");
            let entry = format!("<entry>{node}</entry>");
            assert!(atom(&entry)?.bozo, "{entry}");
            // atom:content has no feed-level meaning, so it is skipped unread there.
            if element != "content" {
                assert!(atom(&node)?.bozo, "{node}");
            }
        }
    }
    Ok(())
}

#[test]
fn unresolved_entity_in_rss_elements_sets_bozo() -> Result<()> {
    for element in [
        "media:title",
        "media:description",
        "media:rating",
        "media:credit",
        "media:copyright",
        "link",
        "comments",
        "pubDate",
        "itunes:duration",
    ] {
        let body = format!("<item><{element}>a &bogus; b</{element}></item>");
        assert!(rss(&body)?.bozo, "{body}");
    }
    for body in [
        "<language>&bogus;</language>",
        "<managingEditor>&bogus;</managingEditor>",
        "<image><title>&bogus;</title></image>",
        "<itunes:owner><itunes:name>&bogus;</itunes:name></itunes:owner>",
    ] {
        assert!(rss(body)?.bozo, "{body}");
    }
    Ok(())
}

#[test]
fn unresolved_entity_outside_rss2_item_text_sets_bozo() -> Result<()> {
    assert!(atom("<id>&bogus;</id>")?.bozo);
    assert!(atom("<entry><author><name>&bogus;</name></author></entry>")?.bozo);
    assert!(rdf("<item><link>&bogus;</link></item>")?.bozo);
    Ok(())
}

#[test]
fn resolvable_entities_stay_clean() -> Result<()> {
    let feed = rss("<item><media:title>a &amp; &#38; b</media:title></item>")?;
    assert!(!feed.bozo);
    assert!(!atom(r#"<title type="xhtml"><div>a &amp; &lt; b</div></title>"#)?.bozo);
    Ok(())
}

#[test]
fn rss_root_xml_lang_is_the_default_language() -> Result<()> {
    let xml = br#"<rss version="2.0" xml:lang="fr"><channel><title>T</title><item><title>a</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert_eq!(feed.feed.language.as_deref(), Some("fr"));
    for detail in [&feed.feed.title_detail, &feed.entries[0].title_detail] {
        let language = detail.as_ref().and_then(|d| d.language.as_deref());
        assert_eq!(language, Some("fr"));
    }
    Ok(())
}

#[test]
fn channel_language_overrides_rss_root_xml_lang() -> Result<()> {
    for (channel, feed_language, title_language) in [
        (r"<channel><language>de</language>", "de", "fr"),
        (
            r#"<channel xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:language>de</dc:language>"#,
            "de",
            "fr",
        ),
        (r#"<channel xml:lang="de">"#, "fr", "de"),
    ] {
        let xml = format!(
            r#"<rss version="2.0" xml:lang="fr">{channel}<title>T</title></channel></rss>"#
        );
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.feed.language.as_deref(), Some(feed_language), "{xml}");
        let detail = feed
            .feed
            .title_detail
            .and_then(|d| d.language)
            .map(|l| l.to_string());
        assert_eq!(detail.as_deref(), Some(title_language), "{xml}");
    }
    Ok(())
}

#[test]
fn self_closing_entry_matches_the_open_close_form() -> Result<()> {
    let cases: [(Document, [&str; 2]); 4] = [
        (atom, ["<entry/>", "<entry></entry>"]),
        (rss, ["<item/>", "<item></item>"]),
        (rdf, ["<item/>", "<item></item>"]),
        (
            rdf,
            [
                r#"<item rdf:about="urn:x"/>"#,
                r#"<item rdf:about="urn:x"></item>"#,
            ],
        ),
    ];
    for (document, [empty, open_close]) in cases {
        let sibling = open_close.replace("></", "><title>a</title></");
        let short = document(&format!("{empty}{sibling}"))?;
        let long = document(&format!("{open_close}{sibling}"))?;
        assert_eq!(short.entries.len(), 2, "{empty}");
        assert_eq!(
            format!("{:?}", short.entries),
            format!("{:?}", long.entries),
            "{empty}"
        );
        assert_eq!(short.entries[1].title.as_deref(), Some("a"), "{empty}");
        assert!(!short.bozo, "{empty}");
    }
    Ok(())
}

#[test]
fn self_closing_entries_respect_max_entries() -> Result<()> {
    let limits = ParserLimits {
        max_entries: 1,
        ..ParserLimits::default()
    };
    for xml in [
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry/><entry/><title>after</title></feed>"#,
        r#"<rss version="2.0"><channel><item/><item/><title>after</title></channel></rss>"#,
        r#"<rdf:RDF xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><item/><item/><channel><title>after</title></channel></rdf:RDF>"#,
    ] {
        let feed = parse_with_limits(xml.as_bytes(), limits)?;
        assert_eq!(feed.entries.len(), 1, "{xml}");
        assert!(feed.bozo, "{xml}");
        assert_eq!(feed.feed.title.as_deref(), Some("after"), "{xml}");
    }
    Ok(())
}

#[test]
fn empty_item_element_keeps_the_earlier_value() -> Result<()> {
    for empty in ["<{}/>", "<{}></{}>"] {
        let item = [
            ("title", "real"),
            ("link", "http://x/a"),
            ("description", "body"),
            ("guid", "urn:x"),
            ("comments", "http://x/c"),
            ("pubDate", "Mon, 01 Jan 2024 00:00:00 GMT"),
            ("author", "a@b.c (Bob)"),
        ]
        .iter()
        .map(|(tag, value)| format!("<{tag}>{value}</{tag}>{}", empty.replace("{}", tag)))
        .collect::<Vec<_>>()
        .concat();
        let feed = rss(&format!("<item>{item}</item>"))?;
        let entry = &feed.entries[0];
        assert_eq!(entry.title.as_deref(), Some("real"));
        assert_eq!(entry.link.as_deref(), Some("http://x/a"));
        assert_eq!(entry.links.len(), 1);
        assert_eq!(entry.summary.as_deref(), Some("body"));
        assert_eq!(entry.id.as_deref(), Some("urn:x"));
        assert_eq!(entry.guidislink, Some(false));
        assert_eq!(entry.comments.as_deref(), Some("http://x/c"));
        assert!(entry.published.is_some());
        assert_eq!(entry.author.as_deref(), Some("a@b.c (Bob)"));
        assert!(entry.author_detail.is_some());
    }
    Ok(())
}

#[test]
fn empty_item_element_adds_no_person_or_tag() -> Result<()> {
    let feed = rss(concat!(
        "<item><dc:date>2024-01-01T00:00:00Z</dc:date><pubDate/>",
        "<author>a@b.c (Bob)</author><dc:creator/><dc:contributor/>",
        "<category/><dc:subject/></item>"
    ))?;
    let entry = &feed.entries[0];
    assert!(entry.published.is_some());
    assert_eq!(entry.author.as_deref(), Some("a@b.c (Bob)"));
    assert_eq!(entry.dc_creator.as_deref(), Some(""));
    assert!(entry.authors.is_empty());
    assert!(entry.contributors.is_empty());
    assert!(entry.tags.is_empty());
    assert_eq!(entry.dc_subject, [""]);
    Ok(())
}

#[test]
fn lone_empty_elements_and_category_domain_are_kept() -> Result<()> {
    let feed = rss(r#"<item><title/><author/><category domain="d"/></item>"#)?;
    let entry = &feed.entries[0];
    assert_eq!(entry.title.as_deref(), Some(""));
    assert_eq!(entry.author.as_deref(), Some(""));
    assert!(entry.author_detail.is_none());
    assert_eq!(entry.tags.len(), 1);
    assert_eq!(entry.tags[0].scheme.as_deref(), Some("d"));
    Ok(())
}

#[test]
fn empty_channel_xml_lang_clears_the_rss_root_default() -> Result<()> {
    let xml = br#"<rss version="2.0" xml:lang="fr"><channel xml:lang=""><title>T</title><item><title>a</title></item></channel></rss>"#;
    let feed = parse(xml)?;
    assert_eq!(feed.feed.language.as_deref(), Some("fr"));
    for detail in [&feed.feed.title_detail, &feed.entries[0].title_detail] {
        assert_eq!(detail.as_ref().and_then(|d| d.language.as_deref()), None);
    }
    Ok(())
}

#[test]
fn empty_language_element_forms_are_equivalent() -> Result<()> {
    for language in [
        "<language/>",
        "<language></language>",
        "<dc:language/>",
        "<dc:language></dc:language>",
    ] {
        for (root, expected) in [(r#" xml:lang="fr""#, Some("fr")), ("", None)] {
            let xml = format!(
                r#"<rss version="2.0"{root} xmlns:dc="http://purl.org/dc/elements/1.1/"><channel>{language}</channel></rss>"#
            );
            let feed = parse(xml.as_bytes())?;
            assert_eq!(feed.feed.language.as_deref(), expected, "{xml}");
        }
    }
    Ok(())
}

#[test]
fn empty_dc_rights_keeps_the_earlier_value() -> Result<()> {
    let feed = rss("<item><dc:rights>r</dc:rights><dc:rights/></item>")?;
    assert_eq!(feed.entries[0].rights.as_deref(), Some("r"));
    assert_eq!(feed.entries[0].dc_rights.as_deref(), Some("r"));
    Ok(())
}

#[test]
fn self_closing_rdf_item_beyond_max_depth_skips_nothing() -> Result<()> {
    let limits = ParserLimits {
        max_nesting_depth: 1,
        ..ParserLimits::default()
    };
    let xml = br#"<rdf:RDF xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><item/><item/></rdf:RDF>"#;
    let feed = parse_with_limits(xml, limits)?;
    assert!(feed.entries.is_empty());
    assert!(feed.bozo);
    let reason = feed.bozo_exception.unwrap_or_default();
    assert!(reason.contains("nesting depth"), "{reason}");
    Ok(())
}

#[test]
fn empty_item_xml_lang_clears_the_rss_root_default() -> Result<()> {
    for (root, channel, expected) in [
        (r#" xml:lang="fr""#, "", None),
        (r#" xml:lang="fr""#, r#" xml:lang="de""#, Some("de")),
        (r#" xml:lang="fr""#, r#" xml:lang="""#, None),
        ("", r#" xml:lang="de""#, Some("de")),
        ("", "", None),
    ] {
        let xml = format!(
            r#"<rss version="2.0"{root}><channel{channel}><item xml:lang=""><title>a</title></item></channel></rss>"#
        );
        let feed = parse(xml.as_bytes())?;
        let detail = feed.entries[0].title_detail.as_ref();
        assert_eq!(
            detail.and_then(|d| d.language.as_deref()),
            expected,
            "{xml}"
        );
    }
    Ok(())
}

#[test]
fn empty_atom_entry_xml_lang_clears_the_feed_language() -> Result<()> {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="fr"><entry xml:lang=""><title>a</title></entry></feed>"#;
    let feed = parse(xml)?;
    let detail = feed.entries[0].title_detail.as_ref();
    assert_eq!(detail.and_then(|d| d.language.as_deref()), None);
    Ok(())
}
