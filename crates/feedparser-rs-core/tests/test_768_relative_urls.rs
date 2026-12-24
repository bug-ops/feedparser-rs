//! Acceptance tests for #768: URL fields and embedded HTML resolve against the document base.

use feedparser_rs::{ParseOptions, ParsedFeed, Result, parse, parse_with_options};

const BASE: &str = "http://example.org/b/";

fn at(path: &str) -> String {
    format!("{BASE}{path}")
}

fn rss(channel: &str) -> String {
    format!(
        "<rss version=\"2.0\" xml:base=\"{BASE}\" \
         xmlns:wfw=\"http://wellformedweb.org/CommentAPI/\" \
         xmlns:atom=\"http://www.w3.org/2005/Atom\" \
         xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" \
         xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
         xmlns:media=\"http://search.yahoo.com/mrss/\">\
         <channel><title>t</title>{channel}</channel></rss>"
    )
}

fn parse_rss(channel: &str) -> Result<ParsedFeed> {
    parse(rss(channel).as_bytes())
}

const HTML: &str = "<![CDATA[<a href=\"a.html\">a</a><img src=\"i.png\">]]>";

fn assert_resolved_html(value: &str) {
    assert!(
        value.contains(&format!("href=\"{}\"", at("a.html"))),
        "{value}"
    );
    assert!(
        value.contains(&format!("src=\"{}\"", at("i.png"))),
        "{value}"
    );
}

#[test]
fn parse_resolves_rss_plain_url_fields() -> Result<()> {
    let feed = parse_rss(
        "<docs>docs</docs>\
         <textInput><title>x</title><description>d</description><name>n</name><link>q</link></textInput>\
         <item><comments>c</comments><wfw:commentRss>r</wfw:commentRss>\
         <atom:id>id1</atom:id></item>",
    )?;
    assert_eq!(feed.feed.docs.as_deref(), Some(at("docs").as_str()));
    let textinput = feed.feed.textinput.as_ref();
    assert_eq!(
        textinput.and_then(|t| t.link.as_deref()),
        Some(at("q").as_str())
    );
    let entry = &feed.entries[0];
    assert_eq!(entry.comments.as_deref(), Some(at("c").as_str()));
    assert_eq!(entry.wfw_comment_rss.as_deref(), Some(at("r").as_str()));
    assert_eq!(entry.id.as_deref(), Some(at("id1").as_str()));
    Ok(())
}

#[test]
fn parse_resolves_rss_channel_image_url_and_link() -> Result<()> {
    let feed = parse_rss("<image><url>i.png</url><link>home</link><title>x</title></image>")?;
    let image = feed.feed.image.as_ref();
    assert_eq!(image.map(|i| i.url.as_str()), Some(at("i.png").as_str()));
    assert_eq!(
        image.and_then(|i| i.link.as_deref()),
        Some(at("home").as_str())
    );
    Ok(())
}

#[test]
fn parse_resolves_atom_ids_person_and_generator_uris() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"{BASE}\">\
         <id>feed-id</id><generator uri=\"gen\">g</generator>\
         <author><name>n</name><uri>me</uri></author>\
         <entry><id>entry-id</id><author><name>m</name><uri>you</uri></author></entry></feed>"
    );
    let feed = parse(xml.as_bytes())?;
    assert_eq!(feed.feed.id.as_deref(), Some(at("feed-id").as_str()));
    let generator = feed.feed.generator_detail.as_ref();
    assert_eq!(
        generator.and_then(|g| g.href.as_deref()),
        Some(at("gen").as_str())
    );
    let author = feed.feed.author_detail.as_ref();
    assert_eq!(
        author.and_then(|a| a.uri.as_deref()),
        Some(at("me").as_str())
    );
    let entry = &feed.entries[0];
    assert_eq!(entry.id.as_deref(), Some(at("entry-id").as_str()));
    let author = entry.author_detail.as_ref();
    assert_eq!(
        author.and_then(|a| a.uri.as_deref()),
        Some(at("you").as_str())
    );
    // With no link element the resolved id is the link.
    assert_eq!(entry.link.as_deref(), Some(at("entry-id").as_str()));
    Ok(())
}

#[test]
fn parse_keeps_guid_and_media_urls_as_written() -> Result<()> {
    let feed = parse_rss(
        "<item><guid isPermaLink=\"false\">g1</guid><itunes:image href=\"it.png\"/>\
         <media:content url=\"m.mp3\"/><media:thumbnail url=\"th.png\"/>\
         <source url=\"src\">s</source></item>",
    )?;
    let entry = &feed.entries[0];
    assert_eq!(entry.id.as_deref(), Some("g1"));
    assert_eq!(entry.media_content[0].url.as_str(), "m.mp3");
    assert_eq!(entry.media_thumbnail[0].url.as_str(), "th.png");
    assert_eq!(
        entry.source.as_ref().and_then(|s| s.href.as_deref()),
        Some("src")
    );
    Ok(())
}

#[test]
fn parse_resolves_embedded_html_in_rss_summary_and_content() -> Result<()> {
    let feed = parse_rss(&format!(
        "<description>{HTML}</description><item><title>{HTML}</title>\
         <description>{HTML}</description><content:encoded>{HTML}</content:encoded></item>"
    ))?;
    assert_resolved_html(feed.feed.subtitle.as_deref().unwrap_or_default());
    let entry = &feed.entries[0];
    for value in [&entry.title, &entry.summary] {
        assert_resolved_html(value.as_deref().unwrap_or_default());
    }
    assert_resolved_html(
        entry
            .summary_detail
            .as_ref()
            .map_or("", |d| d.value.as_str()),
    );
    assert_resolved_html(&entry.content[0].value);
    Ok(())
}

#[test]
fn parse_resolves_embedded_html_in_atom_content() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"{BASE}\"><entry>\
         <title type=\"html\">{HTML}</title><content type=\"html\">{HTML}</content></entry></feed>"
    );
    let feed = parse(xml.as_bytes())?;
    let entry = &feed.entries[0];
    assert_resolved_html(entry.title.as_deref().unwrap_or_default());
    assert_resolved_html(&entry.content[0].value);
    Ok(())
}

#[test]
fn parse_resolves_embedded_html_in_rss10_channel() -> Result<()> {
    let xml = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns=\"http://purl.org/rss/1.0/\" xml:base=\"{BASE}\">\
         <channel><title>t</title><description>{HTML}</description></channel></rdf:RDF>"
    );
    let feed = parse(xml.as_bytes())?;
    assert_resolved_html(feed.feed.subtitle.as_deref().unwrap_or_default());
    Ok(())
}

#[test]
fn parse_resolves_embedded_html_of_dublin_core_fallback() -> Result<()> {
    let xml = format!(
        "<rss version=\"2.0\" xml:base=\"{BASE}\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <channel><item><dc:description>{HTML}</dc:description></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    assert_resolved_html(feed.entries[0].summary.as_deref().unwrap_or_default());
    Ok(())
}

#[test]
fn parse_resolves_embedded_html_against_channel_link_without_xml_base() -> Result<()> {
    let xml = format!(
        "<rss version=\"2.0\"><channel><link>{BASE}</link>\
         <item><description>{HTML}</description></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    assert_resolved_html(feed.entries[0].summary.as_deref().unwrap_or_default());
    Ok(())
}

#[test]
fn parse_leaves_private_and_absolute_embedded_links_as_written() -> Result<()> {
    let feed = parse_rss(
        "<item><description><![CDATA[<a href=\"//127.0.0.1/x\">a</a>\
         <a href=\"http://10.0.0.1/y\">b</a><a href=\"rel\">c</a>]]></description></item>",
    )?;
    let summary = feed.entries[0].summary.clone().unwrap_or_default();
    assert!(summary.contains("href=\"//127.0.0.1/x\""), "{summary}");
    assert!(summary.contains("href=\"http://10.0.0.1/y\""), "{summary}");
    assert!(
        summary.contains(&format!("href=\"{}\"", at("rel"))),
        "{summary}"
    );
    Ok(())
}

#[test]
fn parse_keeps_everything_relative_when_resolution_is_off() -> Result<()> {
    let options = ParseOptions::default().with_resolve_relative_uris(false);
    let channel = format!(
        "<docs>docs</docs><item><comments>c</comments><description>{HTML}</description></item>"
    );
    let feed = parse_with_options(rss(&channel).as_bytes(), &options)?;
    assert_eq!(feed.feed.docs.as_deref(), Some("docs"));
    let entry = &feed.entries[0];
    assert_eq!(entry.comments.as_deref(), Some("c"));
    let summary = entry.summary.clone().unwrap_or_default();
    assert!(summary.contains("href=\"a.html\""), "{summary}");
    Ok(())
}

#[test]
fn parse_keeps_embedded_links_relative_without_sanitizing() -> Result<()> {
    let options = ParseOptions::default().with_sanitize_html(false);
    let channel = format!("<item><description>{HTML}</description></item>");
    let feed = parse_with_options(rss(&channel).as_bytes(), &options)?;
    let summary = feed.entries[0].summary.clone().unwrap_or_default();
    assert!(summary.contains("href=\"a.html\""), "{summary}");
    Ok(())
}

#[test]
fn parse_bounds_the_growth_from_resolved_embedded_urls() -> Result<()> {
    let base = format!("http://example.org/{}/", "d".repeat(470));
    let count = 9000;
    let xml = format!(
        "<rss version=\"2.0\" xml:base=\"{base}\"><channel><item>\
         <description><![CDATA[{}]]></description></item></channel></rss>",
        "<img src=a>".repeat(count)
    );
    let feed = parse(xml.as_bytes())?;
    let summary = feed.entries[0].summary.clone().unwrap_or_default();
    assert!(
        summary.contains(&format!("src=\"{base}a\"")),
        "nothing resolved"
    );
    assert!(summary.contains("src=\"a\""), "budget never ran out");
    assert_eq!(summary.matches("<img").count(), count);
    assert!(summary.len() < 2_500_000, "{} bytes", summary.len());
    Ok(())
}

#[test]
fn parse_resolves_atom_source_urls_before_guidislink() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"{BASE}\">\
         <entry><source><id>sid</id></source></entry>\
         <entry><source xml:base=\"sub/\"><link href=\"page\"/>\
         <title type=\"html\">&lt;a href=\"t\"&gt;t&lt;/a&gt;</title>\
         <rights type=\"html\">&lt;a href=\"r\"&gt;r&lt;/a&gt;</rights></source></entry></feed>"
    );
    let feed = parse(xml.as_bytes())?;

    let by_id = feed.entries[0].source.as_ref();
    assert_eq!(
        by_id.and_then(|s| s.id.as_deref()),
        Some(at("sid").as_str())
    );
    assert_eq!(
        by_id.and_then(|s| s.link.as_deref()),
        Some(at("sid").as_str())
    );
    assert_eq!(by_id.and_then(|s| s.guidislink), Some(true));

    let linked = feed.entries[1].source.as_ref();
    assert_eq!(
        linked.and_then(|s| s.link.as_deref()),
        Some(at("sub/page").as_str())
    );
    assert_eq!(
        linked.map(|s| s.links[0].href.as_str()),
        Some(at("sub/page").as_str())
    );
    let title = linked.and_then(|s| s.title.as_deref()).unwrap_or_default();
    assert!(
        title.contains(&format!("href=\"{}\"", at("sub/t"))),
        "{title}"
    );
    let rights = linked.and_then(|s| s.rights.as_deref()).unwrap_or_default();
    assert!(
        rights.contains(&format!("href=\"{}\"", at("sub/r"))),
        "{rights}"
    );
    Ok(())
}
