//! Regression tests for text after child elements (#600), entities in unread content
//! (#601), xhtml without a wrapper (#602), empty elements (#603, #604) and empty
//! `xml:lang` (#605).

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:wfw="http://wellformedweb.org/CommentAPI/" xmlns:creativeCommons="http://backend.userland.com/creativeCommonsRssModule""#;

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<rss version="2.0" {NS}><channel>{channel}</channel></rss>"#).as_bytes())
}

fn item(body: &str) -> Result<ParsedFeed> {
    rss(&format!("<item>{body}</item>"))
}

fn atom(body: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<feed xmlns="http://www.w3.org/2005/Atom">{body}</feed>"#).as_bytes())
}

fn entry(body: &str) -> Result<ParsedFeed> {
    atom(&format!("<entry>{body}</entry>"))
}

fn rdf(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<rdf:RDF xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">{body}</rdf:RDF>"#
        )
        .as_bytes(),
    )
}

#[test]
fn text_after_a_child_element_is_kept() -> Result<()> {
    // Sanitized prose keeps the child markup (#621).
    let feed = item("<title>head <b>x <i>y</i></b> tail</title><link>http://a</link>")?;
    assert_eq!(
        feed.entries[0].title.as_deref(),
        Some("head <b>x <i>y</i></b> tail")
    );
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://a"));
    assert!(!feed.bozo);

    let feed = entry(r#"<summary type="html">head <b>x</b> tail</summary><id>i</id>"#)?;
    assert_eq!(
        feed.entries[0].summary.as_deref(),
        Some("head <b>x</b> tail")
    );
    assert_eq!(feed.entries[0].id.as_deref(), Some("i"));

    let feed = item("<title>a <b>x</b> &bogus; tail</title>")?;
    assert_eq!(
        feed.entries[0].title.as_deref(),
        Some("a <b>x</b> &amp;bogus; tail")
    );
    assert!(feed.bozo);
    Ok(())
}

#[test]
fn unresolved_entity_in_unread_content_sets_bozo() -> Result<()> {
    for feed in [
        rss("<foo>a &bogus;</foo>")?,
        rss("&bogus;")?,
        item("<foo><bar>&bogus;</bar></foo>")?,
        atom("<content>a &bogus; b</content>")?,
        entry(r#"<link href="http://a">&bogus;</link>"#)?,
        rdf("<foo>&bogus;</foo>")?,
    ] {
        assert!(feed.bozo);
    }
    assert!(!rss("<foo>a &amp; &#38;</foo>")?.bozo);
    Ok(())
}

#[test]
fn xhtml_without_a_div_wrapper_sets_bozo() -> Result<()> {
    // Feed-level <content> is skipped, so only its entity can flag it there.
    for (body, feed_level_bozo) in [
        (r#"<title type="xhtml">plain</title>"#, true),
        (
            r#"<content type="xhtml">&bogus;<div>x</div></content>"#,
            true,
        ),
        (r#"<content type="xhtml">plain</content>"#, false),
    ] {
        assert!(entry(body)?.bozo, "{body}");
        assert_eq!(atom(body)?.bozo, feed_level_bozo, "{body}");
    }
    let feed = entry(r#"<title type="xhtml"><div/></title><id>i</id>"#)?;
    assert!(!feed.bozo);
    assert_eq!(feed.entries[0].title.as_deref(), Some(""));
    assert_eq!(feed.entries[0].id.as_deref(), Some("i"));
    Ok(())
}

#[test]
fn empty_elements_keep_earlier_values() -> Result<()> {
    let feed = rdf(
        "<item><title>t</title><title></title><link>http://l</link><link></link><description>d</description><description></description></item>",
    )?;
    let first = &feed.entries[0];
    assert_eq!(first.title.as_deref(), Some("t"));
    assert_eq!(first.link.as_deref(), Some("http://l"));
    assert_eq!(first.links.len(), 1);
    assert_eq!(first.summary.as_deref(), Some("d"));

    let feed = rss(
        "<title>real</title><title></title><link>http://l</link><link></link><description>d</description><description></description>",
    )?;
    assert_eq!(feed.feed.title.as_deref(), Some("real"));
    assert_eq!(feed.feed.links.len(), 1);
    assert_eq!(feed.feed.subtitle.as_deref(), Some("d"));

    let feed = entry(
        r#"<title>real</title><title></title><id>i</id><id></id><summary>s</summary><summary></summary><link href=""/><link href="http://a"/>"#,
    )?;
    let first = &feed.entries[0];
    assert_eq!(first.title.as_deref(), Some("real"));
    assert_eq!(first.id.as_deref(), Some("i"));
    assert_eq!(first.summary.as_deref(), Some("s"));
    assert_eq!(first.link.as_deref(), Some("http://a"));
    assert_eq!(first.links.len(), 1);
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn empty_item_namespace_elements_add_nothing() -> Result<()> {
    let feed = item(concat!(
        "<content:encoded>x</content:encoded><content:encoded/>",
        "<wfw:commentRss/>",
        "<creativeCommons:license>http://l</creativeCommons:license><creativeCommons:license/>",
        "<itunes:title>t</itunes:title><itunes:title/>",
        "<itunes:author>a</itunes:author><itunes:author></itunes:author>",
        "<itunes:subtitle>s</itunes:subtitle><itunes:subtitle/>",
        "<itunes:summary>m</itunes:summary><itunes:summary/>",
        "<itunes:episodeType>full</itunes:episodeType><itunes:episodeType/>",
    ))?;
    let first = &feed.entries[0];
    assert_eq!(first.content.len(), 1);
    assert_eq!(first.wfw_comment_rss, None);
    assert_eq!(first.license.as_deref(), Some("http://l"));
    assert_eq!(first.authors.len(), 1);
    let itunes = first.itunes.as_deref();
    assert_eq!(itunes.and_then(|i| i.title.as_deref()), Some("t"));
    assert_eq!(itunes.and_then(|i| i.author.as_deref()), Some("a"));
    assert_eq!(itunes.and_then(|i| i.subtitle.as_deref()), Some("s"));
    assert_eq!(itunes.and_then(|i| i.summary.as_deref()), Some("m"));
    assert_eq!(itunes.and_then(|i| i.episode_type.as_deref()), Some("full"));

    let feed = item("<itunes:author/>")?;
    assert!(feed.entries[0].authors.is_empty());
    assert_eq!(feed.entries[0].author, None);
    Ok(())
}

#[test]
fn empty_item_elements_do_not_block_fallbacks() -> Result<()> {
    let feed = item("<author/><itunes:author>Real</itunes:author>")?;
    assert_eq!(feed.entries[0].author.as_deref(), Some("Real"));

    for link in ["<link/>", "<link></link>"] {
        let feed = item(&format!("{link}<guid>http://u</guid>"))?;
        assert_eq!(feed.entries[0].link.as_deref(), Some("http://u"), "{link}");
        assert_eq!(feed.entries[0].links.len(), 1, "{link}");
        assert_eq!(feed.entries[0].guidislink, Some(true), "{link}");
    }

    let feed = item("<guid/><guid>http://u</guid>")?;
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://u"));

    let feed = item("<dc:title/><dc:title>real</dc:title>")?;
    assert_eq!(feed.entries[0].title.as_deref(), Some("real"));
    Ok(())
}

#[test]
fn empty_xml_lang_clears_the_inherited_language() -> Result<()> {
    let rdf10 = parse(
        br#"<rdf:RDF xml:lang="fr" xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><item xml:lang=""><title>a</title></item></rdf:RDF>"#,
    )?;
    let rss20 = parse(
        br#"<rss version="2.0"><channel xml:lang="de"><item xml:lang=""><title>a</title></item></channel></rss>"#,
    )?;
    for feed in [rdf10, rss20] {
        let detail = feed.entries[0].title_detail.as_ref();
        assert_eq!(detail.and_then(|d| d.language.as_deref()), None);
    }
    Ok(())
}

#[test]
fn over_deep_inline_markup_keeps_later_items() -> Result<()> {
    let deep = format!("a {}b{} c", "<b>".repeat(150), "</b>".repeat(150));
    let feed = rss(&format!(
        "<item><title>{deep}</title></item><item><title>next</title></item>"
    ))?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 2);
    let title = feed.entries[0].title.as_deref().unwrap_or_default();
    assert!(
        title.starts_with("a <b>") && title.ends_with("</b> c"),
        "{title}"
    );
    assert_eq!(title.replace("<b>", "").replace("</b>", ""), "a  c");
    assert_eq!(feed.entries[1].title.as_deref(), Some("next"));
    Ok(())
}

#[test]
fn text_and_skipped_elements_share_the_depth_limit() -> Result<()> {
    let limits = ParserLimits::default()
        .with_max_nesting_depth(6)
        .with_max_entries(1);
    for element in ["title", "unknown"] {
        for (inner, too_deep) in [("<a>x</a>", false), ("<a><a>x</a></a>", true)] {
            let xml = format!(
                r#"<rss version="2.0"><channel><item><{element}>{inner}</{element}></item></channel></rss>"#
            );
            let feed = parse_with_limits(xml.as_bytes(), limits)?;
            assert_eq!(feed.bozo, too_deep, "{xml}");
        }
    }
    // Skipped over-limit entries must not inflate the depth of what follows.
    let xml = format!(
        r#"<rss version="2.0"><channel>{}<title><a>x</a></title></channel></rss>"#,
        "<item><title>t</title></item>".repeat(10)
    );
    let feed = parse_with_limits(xml.as_bytes(), limits)?;
    assert_eq!(
        feed.feed.title.as_deref(),
        Some(r#"<a rel="nofollow noopener noreferrer">x</a>"#)
    );
    Ok(())
}

#[test]
fn recovered_mismatched_end_tags_do_not_inflate_the_depth() -> Result<()> {
    let bad = "<entry><title>t</title><foo></bar></entry>".repeat(150);
    let feed = atom(&format!("{bad}<entry><title>a <b>x</b> c</title></entry>"))?;
    assert!(feed.bozo);
    let title = feed.entries.last().and_then(|e| e.title.as_deref());
    assert_eq!(title, Some("a <b>x</b> c"));
    Ok(())
}

#[test]
fn structured_children_are_not_glued_into_values() -> Result<()> {
    let person = "<name>John Doe</name><uri>http://example.com</uri>";
    let feed = item(&format!(
        "<author>{person}</author><pubDate><d>Mon, 01 Jan 2024 00:00:00 GMT</d><x>1</x></pubDate><guid><v>urn:a</v><v>b</v></guid>"
    ))?;
    let first = &feed.entries[0];
    assert_eq!(first.author.as_deref(), Some("John Doe"));
    assert_eq!(first.id.as_deref(), Some("urn:a"));
    assert!(first.published.is_some());
    assert_eq!(first.title, None);

    let feed = item(&format!("<dc:creator>{person}</dc:creator>"))?;
    assert_eq!(feed.entries[0].dc_creator.as_deref(), Some("John Doe"));

    let feed = rss(&format!(
        "<managingEditor>{person}</managingEditor><webMaster>{person}</webMaster>"
    ))?;
    assert_eq!(feed.feed.author.as_deref(), Some("John Doe"));
    assert_eq!(feed.feed.publisher.as_deref(), Some("John Doe"));
    Ok(())
}

#[test]
fn xhtml_wrapper_must_be_a_div() -> Result<()> {
    for (body, kept) in [
        ("<p>a</p><p>b</p>", "<p>a</p><p>b</p>"),
        ("<span>Hello</span> world", "<span>Hello</span> world"),
        ("<br/><div>x</div>", "<br><div>x</div>"),
    ] {
        let feed = entry(&format!(
            r#"<content type="xhtml">{body}</content><id>i</id>"#
        ))?;
        assert!(feed.bozo, "{body}");
        assert_eq!(feed.entries[0].content[0].value, kept, "{body}");
        assert_eq!(feed.entries[0].id.as_deref(), Some("i"), "{body}");
    }
    let feed = entry(
        r#"<content type="xhtml"><x:div xmlns:x="http://www.w3.org/1999/xhtml">a</x:div></content>"#,
    )?;
    assert!(!feed.bozo);
    assert_eq!(feed.entries[0].content[0].value, "a");
    Ok(())
}

#[test]
fn lone_empty_dc_rights_records_presence() -> Result<()> {
    let feed = item("<dc:rights/>")?;
    assert_eq!(feed.entries[0].rights.as_deref(), Some(""));
    assert_eq!(feed.entries[0].dc_rights.as_deref(), Some(""));
    Ok(())
}

#[test]
fn direct_text_at_the_nesting_limit_is_kept() -> Result<()> {
    // rss, channel, item and title are exactly four open elements.
    let limits = ParserLimits::default().with_max_nesting_depth(4);
    let xml = br#"<rss version="2.0"><channel><item><title>t</title></item></channel></rss>"#;
    let feed = parse_with_limits(xml, limits)?;
    assert!(!feed.bozo);
    assert_eq!(feed.entries[0].title.as_deref(), Some("t"));
    Ok(())
}

#[test]
fn geo_point_children_are_read() -> Result<()> {
    let geo = r#"xmlns:geo="http://www.w3.org/2003/01/geo/wgs84_pos#""#;
    let point =
        "<geo:Point><geo:alt>0</geo:alt><geo:lat>45</geo:lat><geo:long>7</geo:long></geo:Point>";
    let documents = [
        format!(r#"<rss version="2.0" {geo}><channel>{point}<item>{point}</item></channel></rss>"#),
        format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom" {geo}>{point}<entry>{point}</entry></feed>"#
        ),
        format!(
            r#"<rdf:RDF xmlns="http://purl.org/rss/1.0/" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" {geo}><channel>{point}</channel><item>{point}</item></rdf:RDF>"#
        ),
    ];
    for xml in documents {
        let feed = parse(xml.as_bytes())?;
        assert!(!feed.bozo, "{xml}");
        let entry = &feed.entries[0];
        for (lat, long, geometry) in [
            (&feed.feed.geo_lat, &feed.feed.geo_long, &feed.feed.r#where),
            (&entry.geo_lat, &entry.geo_long, &entry.r#where),
        ] {
            assert_eq!(lat.as_deref(), Some("45"), "{xml}");
            assert_eq!(long.as_deref(), Some("7"), "{xml}");
            assert!(geometry.is_some(), "{xml}");
        }
    }
    Ok(())
}
