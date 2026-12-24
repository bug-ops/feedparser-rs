//! Acceptance tests for #779: links inside HTML resolve against the base of their own value.

use feedparser_rs::{ParseOptions, ParsedFeed, Result, parse, parse_with_options};

const NS: &str = "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\"";

fn link(href: &str) -> String {
    format!("<![CDATA[<a href=\"{href}\">x</a>]]>")
}

fn rss(channel: &str) -> String {
    format!(
        "<rss version=\"2.0\" xml:base=\"http://root.org/\" {NS}><channel>{channel}</channel></rss>"
    )
}

fn parse_rss(channel: &str) -> Result<ParsedFeed> {
    parse(rss(channel).as_bytes())
}

fn assert_links(value: Option<&str>, url: &str, field: &str) {
    let value = value.unwrap_or_default();
    assert!(
        value.contains(&format!("href=\"{url}\"")),
        "{field}: {value:?} lacks {url}"
    );
}

#[test]
fn parse_resolves_issue_reproducer() -> Result<()> {
    let feed = parse_rss(&format!(
        "<item><itunes:summary xml:base=\"http://own.org/\">{}</itunes:summary>\
         <dc:rights>{}</dc:rights></item>",
        link("p"),
        link("r")
    ))?;
    let entry = &feed.entries[0];
    let own = "http://own.org/p";
    assert_links(entry.summary.as_deref(), own, "summary");
    let itunes = entry.itunes.as_ref();
    assert_links(
        itunes.and_then(|i| i.summary.as_deref()),
        own,
        "itunes.summary",
    );
    assert_links(entry.dc_rights.as_deref(), "http://root.org/r", "dc_rights");
    Ok(())
}

#[test]
fn parse_resolves_entry_fields_against_their_own_base() -> Result<()> {
    let elements = [
        "dc:rights",
        "media:title",
        "media:description",
        "itunes:title",
        "itunes:subtitle",
        "itunes:summary",
    ];
    for element in elements {
        for (attribute, url) in [
            ("", "http://root.org/p"),
            (" xml:base=\"http://own.org/\"", "http://own.org/p"),
        ] {
            let feed = parse_rss(&format!(
                "<item><{element}{attribute}>{}</{element}></item>",
                link("p")
            ))?;
            let entry = &feed.entries[0];
            let itunes = entry.itunes.as_ref();
            let value = match element {
                "dc:rights" => entry.dc_rights.as_deref(),
                "media:title" => entry.media_title.as_deref(),
                "media:description" => entry.media_description.as_deref(),
                "itunes:title" => itunes.and_then(|i| i.title.as_deref()),
                "itunes:subtitle" => itunes.and_then(|i| i.subtitle.as_deref()),
                _ => itunes.and_then(|i| i.summary.as_deref()),
            };
            assert_links(value, url, element);
        }
    }
    Ok(())
}

#[test]
fn parse_resolves_channel_rights_image_and_text_input() -> Result<()> {
    let html = link("p");
    let feed = parse_rss(&format!(
        "<dc:rights>{html}</dc:rights>\
         <image><url>i.png</url><title>{html}</title><description>{html}</description></image>\
         <textInput><title>{html}</title><description>{html}</description></textInput>"
    ))?;
    let url = "http://root.org/p";
    let image = feed.feed.image.as_ref();
    let input = feed.feed.textinput.as_ref();
    for (field, value) in [
        ("dc_rights", feed.feed.dc_rights.as_deref()),
        ("image.title", image.and_then(|i| i.title.as_deref())),
        (
            "image.description",
            image.and_then(|i| i.description.as_deref()),
        ),
        ("textinput.title", input.and_then(|i| i.title.as_deref())),
        (
            "textinput.description",
            input.and_then(|i| i.description.as_deref()),
        ),
    ] {
        assert_links(value, url, field);
    }
    Ok(())
}

#[test]
fn parse_resolves_channel_value_against_a_later_channel_link() -> Result<()> {
    let xml = format!(
        "<rss version=\"2.0\" {NS}><channel><dc:rights>{}</dc:rights>\
         <link>http://late.org/</link></channel></rss>",
        link("p")
    );
    let feed = parse(xml.as_bytes())?;
    assert_links(
        feed.feed.dc_rights.as_deref(),
        "http://late.org/p",
        "dc_rights",
    );
    Ok(())
}

#[test]
fn parse_uses_the_base_of_the_last_value() -> Result<()> {
    let html = link("p");
    let feed = parse_rss(&format!(
        "<item><dc:rights xml:base=\"http://one.org/\">{html}</dc:rights>\
         <dc:rights xml:base=\"http://two.org/\">{html}</dc:rights></item>"
    ))?;
    assert_links(
        feed.entries[0].dc_rights.as_deref(),
        "http://two.org/p",
        "dc_rights",
    );
    Ok(())
}

#[test]
fn parse_resolves_atom_source_title_and_rights() -> Result<()> {
    let html = link("p").replace("<![CDATA[", "").replace("]]>", "");
    let html = html.replace('<', "&lt;").replace('>', "&gt;");
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/\"><entry><source>\
         <title type=\"html\" xml:base=\"http://title.org/\">{html}</title>\
         <rights type=\"html\" xml:base=\"http://rights.org/\">{html}</rights>\
         </source></entry></feed>"
    );
    let feed = parse(xml.as_bytes())?;
    let source = feed.entries[0].source.as_ref();
    assert_links(
        source.and_then(|s| s.title.as_deref()),
        "http://title.org/p",
        "source.title",
    );
    assert_links(
        source.and_then(|s| s.rights.as_deref()),
        "http://rights.org/p",
        "source.rights",
    );
    Ok(())
}

#[test]
fn parse_applies_xml_base_of_the_xhtml_wrapper() -> Result<()> {
    let body =
        "<div xmlns=\"http://www.w3.org/1999/xhtml\" xml:base=\"sub/\"><a href=\"p\">x</a></div>";
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"http://root.org/\"><entry>\
         <summary type=\"xhtml\">{body}</summary><content type=\"xhtml\">{body}</content>\
         </entry></feed>"
    );
    let feed = parse(xml.as_bytes())?;
    let entry = &feed.entries[0];
    let url = "http://root.org/sub/p";
    let base = Some("http://root.org/sub/");
    assert_links(entry.summary.as_deref(), url, "summary");
    assert_links(
        entry.content.first().map(|c| c.value.as_str()),
        url,
        "content",
    );
    let detail = entry.summary_detail.as_ref();
    assert_eq!(detail.and_then(|d| d.base.as_deref()), base);
    assert_eq!(entry.content.first().and_then(|c| c.base.as_deref()), base);
    Ok(())
}

#[test]
fn parse_keeps_embedded_links_without_url_resolution() -> Result<()> {
    let html = link("p");
    let xml = rss(&format!(
        "<dc:rights>{html}</dc:rights><item>\
         <itunes:summary xml:base=\"http://own.org/\">{html}</itunes:summary></item>"
    ));
    for options in [
        ParseOptions::default().with_resolve_relative_uris(false),
        ParseOptions::default().with_sanitize_html(false),
    ] {
        let feed = parse_with_options(xml.as_bytes(), &options)?;
        let entry = &feed.entries[0];
        let itunes = entry.itunes.as_ref();
        assert_links(feed.feed.dc_rights.as_deref(), "p", "dc_rights");
        assert_links(
            itunes.and_then(|i| i.summary.as_deref()),
            "p",
            "itunes.summary",
        );
    }
    Ok(())
}
