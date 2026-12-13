//! #621: sanitized prose fields keep child markup; unsanitized ones stay text-only.

use feedparser_rs::{
    ParseOptions, ParsedFeed, ParserLimits, Result, TextConstruct, TextType, parse,
    parse_with_limits, parse_with_options,
};

const MARKUP: &str = "<p>One.</p><p>Two.</p><script>x()</script>";
const KEPT: &str = "<p>One.</p><p>Two.</p>";
const XHTML_MIME: &str = "application/xhtml+xml";

const NS: &str = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:media="http://search.yahoo.com/mrss/" xmlns:content="http://purl.org/rss/1.0/modules/content/""#;

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<rss version="2.0" {NS}><channel>{channel}</channel></rss>"#).as_bytes())
}

fn atom_data(body: &str) -> String {
    format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}>{body}</feed>"#)
}

fn atom(body: &str) -> Result<ParsedFeed> {
    parse(atom_data(body).as_bytes())
}

fn el(name: &str) -> String {
    format!("<{name}>{MARKUP}</{name}>")
}

fn assert_kept(value: Option<&str>, field: &str) {
    let value = value.unwrap_or_default();
    assert!(value.contains(KEPT), "{field}: {value:?}");
    assert!(!value.contains("<script"), "{field}: {value:?}");
}

fn assert_pair(value: Option<&str>, detail: Option<&TextConstruct>, field: &str) {
    assert_kept(value, field);
    assert_eq!(
        detail.map(|d| d.content_type),
        Some(TextType::Xhtml),
        "{field}"
    );
    assert_kept(detail.map(|d| d.value.as_str()), field);
}

#[test]
fn rss_channel_title() -> Result<()> {
    let feed = rss(&el("title"))?.feed;
    assert_pair(feed.title.as_deref(), feed.title_detail.as_ref(), "title");
    Ok(())
}

#[test]
fn rss_channel_description() -> Result<()> {
    let feed = rss(&el("description"))?.feed;
    assert_pair(
        feed.subtitle.as_deref(),
        feed.subtitle_detail.as_ref(),
        "subtitle",
    );
    Ok(())
}

#[test]
fn rss_channel_copyright() -> Result<()> {
    let feed = rss(&el("copyright"))?.feed;
    assert_pair(
        feed.rights.as_deref(),
        feed.rights_detail.as_ref(),
        "rights",
    );
    Ok(())
}

#[test]
fn rss_channel_dc_rights() -> Result<()> {
    let feed = rss(&el("dc:rights"))?.feed;
    assert_kept(feed.dc_rights.as_deref(), "dc_rights");
    Ok(())
}

#[test]
fn rss_channel_image_title_and_description() -> Result<()> {
    let body = format!(
        "<image><url>http://i/</url>{}{}</image>",
        el("title"),
        el("description")
    );
    let image = rss(&body)?.feed.image;
    let image = image.as_ref();
    assert_kept(image.and_then(|i| i.title.as_deref()), "image.title");
    assert_kept(
        image.and_then(|i| i.description.as_deref()),
        "image.description",
    );
    Ok(())
}

#[test]
fn rss_channel_textinput_title_and_description() -> Result<()> {
    let body = format!(
        "<textInput>{}{}<name>q</name><link>http://s/</link></textInput>",
        el("title"),
        el("description")
    );
    let input = rss(&body)?.feed.textinput;
    let input = input.as_ref();
    assert_kept(input.and_then(|i| i.title.as_deref()), "textinput.title");
    assert_kept(
        input.and_then(|i| i.description.as_deref()),
        "textinput.description",
    );
    Ok(())
}

#[test]
fn rss_channel_itunes_subtitle_and_summary() -> Result<()> {
    let body = format!("{}{}", el("itunes:subtitle"), el("itunes:summary"));
    let itunes = rss(&body)?.feed.itunes;
    let itunes = itunes.as_ref();
    assert_kept(
        itunes.and_then(|i| i.subtitle.as_deref()),
        "itunes.subtitle",
    );
    assert_kept(itunes.and_then(|i| i.summary.as_deref()), "itunes.summary");
    Ok(())
}

#[test]
fn rss_item_title_and_description() -> Result<()> {
    let body = format!("<item>{}{}</item>", el("title"), el("description"));
    let feed = rss(&body)?;
    let entry = &feed.entries[0];
    assert_pair(entry.title.as_deref(), entry.title_detail.as_ref(), "title");
    assert_pair(
        entry.summary.as_deref(),
        entry.summary_detail.as_ref(),
        "summary",
    );
    Ok(())
}

#[test]
fn rss_item_content_encoded() -> Result<()> {
    let feed = rss(&format!("<item>{}</item>", el("content:encoded")))?;
    let content = feed.entries[0].content.first();
    assert_kept(content.map(|c| c.value.as_str()), "content");
    assert_eq!(
        content.and_then(|c| c.content_type.as_deref()),
        Some(XHTML_MIME)
    );
    Ok(())
}

#[test]
fn rss_item_dc_rights_and_media_text() -> Result<()> {
    let body = format!(
        "<item>{}{}{}</item>",
        el("dc:rights"),
        el("media:title"),
        el("media:description")
    );
    let feed = rss(&body)?;
    let entry = &feed.entries[0];
    assert_kept(entry.dc_rights.as_deref(), "dc_rights");
    assert_kept(entry.media_title.as_deref(), "media_title");
    assert_kept(entry.media_description.as_deref(), "media_description");
    Ok(())
}

#[test]
fn rss_item_itunes_text() -> Result<()> {
    let body = format!(
        "<item>{}{}{}</item>",
        el("itunes:title"),
        el("itunes:subtitle"),
        el("itunes:summary")
    );
    let feed = rss(&body)?;
    let itunes = feed.entries[0].itunes.as_ref();
    assert_kept(itunes.and_then(|i| i.title.as_deref()), "itunes.title");
    assert_kept(
        itunes.and_then(|i| i.subtitle.as_deref()),
        "itunes.subtitle",
    );
    assert_kept(itunes.and_then(|i| i.summary.as_deref()), "itunes.summary");
    Ok(())
}

#[test]
fn rss_item_source_title() -> Result<()> {
    let feed = rss(&format!(
        r#"<item><source url="http://s/">{MARKUP}</source></item>"#
    ))?;
    let source = feed.entries[0].source.as_ref();
    assert_kept(source.and_then(|s| s.title.as_deref()), "source.title");
    Ok(())
}

#[test]
fn atom_source_title_and_rights() -> Result<()> {
    let body = format!(
        "<entry><source>{}{}</source></entry>",
        el("title"),
        el("rights")
    );
    let feed = atom(&body)?;
    let source = feed.entries[0].source.as_ref();
    assert_kept(source.and_then(|s| s.title.as_deref()), "source.title");
    assert_kept(source.and_then(|s| s.rights.as_deref()), "source.rights");
    Ok(())
}

#[test]
fn atom_feed_text_constructs_of_every_type() -> Result<()> {
    for kind in ["text", "html", "xhtml"] {
        let body = ["title", "subtitle", "rights"]
            .map(|n| format!(r#"<{n} type="{kind}">{MARKUP}</{n}>"#))
            .concat();
        let feed = atom(&body)?.feed;
        assert_pair(feed.title.as_deref(), feed.title_detail.as_ref(), kind);
        assert_pair(
            feed.subtitle.as_deref(),
            feed.subtitle_detail.as_ref(),
            kind,
        );
        assert_pair(feed.rights.as_deref(), feed.rights_detail.as_ref(), kind);
    }
    Ok(())
}

#[test]
fn atom_entry_text_constructs_of_every_type() -> Result<()> {
    for kind in ["text", "html", "xhtml"] {
        let body = ["title", "summary", "rights", "content"]
            .map(|n| format!(r#"<{n} type="{kind}">{MARKUP}</{n}>"#))
            .concat();
        let feed = atom(&format!("<entry>{body}</entry>"))?;
        let entry = &feed.entries[0];
        assert_pair(entry.title.as_deref(), entry.title_detail.as_ref(), kind);
        assert_pair(
            entry.summary.as_deref(),
            entry.summary_detail.as_ref(),
            kind,
        );
        assert_pair(entry.rights.as_deref(), entry.rights_detail.as_ref(), kind);
        let content = entry.content.first();
        assert_kept(content.map(|c| c.value.as_str()), kind);
        assert_eq!(
            content.and_then(|c| c.content_type.as_deref()),
            Some(XHTML_MIME),
            "{kind}"
        );
    }
    Ok(())
}

#[test]
fn text_typed_title_with_child_markup_is_sanitized_and_promoted() -> Result<()> {
    let data = atom_data(r#"<title type="text">a<script>x</script></title>"#);
    let feed = parse(data.as_bytes())?.feed;
    let title = feed.title.as_deref().unwrap_or_default();
    assert!(!title.contains("<script"), "{title}");
    assert_eq!(
        feed.title_detail.map(|d| d.content_type),
        Some(TextType::Xhtml)
    );

    let options = ParseOptions::default().with_sanitize_html(false);
    let feed = parse_with_options(data.as_bytes(), &options)?.feed;
    assert_eq!(feed.title.as_deref(), Some("a<script>x</script>"));
    Ok(())
}

#[test]
fn field_without_child_elements_is_unchanged() -> Result<()> {
    let feed = atom(r#"<title type="text">a &lt;b&gt; c</title>"#)?.feed;
    assert_eq!(feed.title.as_deref(), Some("a <b> c"));
    assert_eq!(
        feed.title_detail.map(|d| d.content_type),
        Some(TextType::Text)
    );
    Ok(())
}

#[test]
fn unsanitized_podcast_prose_stays_text_only() -> Result<()> {
    let body = format!(
        r#"<podcast:funding xmlns:podcast="https://podcastindex.org/namespace/1.0" url="http://f">{KEPT}</podcast:funding><item><podcast:soundbite xmlns:podcast="https://podcastindex.org/namespace/1.0" startTime="1" duration="2">{KEPT}</podcast:soundbite></item>"#
    );
    let feed = rss(&body)?;
    let funding = feed
        .feed
        .podcast
        .as_ref()
        .and_then(|p| p.funding.first())
        .and_then(|f| f.message.as_deref());
    assert_eq!(funding, Some("One.Two."));
    let soundbite = feed.entries[0]
        .podcast
        .as_ref()
        .and_then(|p| p.soundbite.first())
        .and_then(|s| s.title.as_deref());
    assert_eq!(soundbite, Some("One.Two."));
    Ok(())
}

#[test]
fn kept_markup_respects_max_text_length() -> Result<()> {
    let limit = 64;
    let options = ParseOptions::default()
        .with_sanitize_html(false)
        .with_limits(ParserLimits::default().with_max_text_length(limit));
    let prefix = "&lt;".repeat(limit);
    let data = format!(
        r#"<rss version="2.0"><channel><item><description>{prefix}<p>{}</p></description></item></channel></rss>"#,
        "y".repeat(limit)
    );
    let feed = parse_with_options(data.as_bytes(), &options)?;
    assert!(feed.bozo);
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(summary.len() <= limit, "{}: {summary}", summary.len());
    assert!(summary.starts_with("&lt;"), "{summary}");
    Ok(())
}

#[test]
fn kept_markup_respects_max_nesting_depth() -> Result<()> {
    let data = format!(
        r#"<rss version="2.0"><channel><item><description>{}deep{}</description></item></channel></rss>"#,
        "<div>".repeat(20),
        "</div>".repeat(20)
    );
    let feed = parse_with_limits(
        data.as_bytes(),
        ParserLimits::default().with_max_nesting_depth(8),
    )?;
    assert!(feed.bozo);
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(!summary.contains("deep"), "{summary}");
    Ok(())
}

fn assert_html(detail: Option<&TextConstruct>) {
    assert_eq!(detail.map(|d| d.content_type), Some(TextType::Html));
}

fn assert_no_handler(value: Option<&str>) {
    let value = value.unwrap_or_default();
    assert!(!value.contains("onerror"), "{value}");
}

#[test]
fn media_title_fallback_is_sanitized() -> Result<()> {
    for media in [
        r#"<media:title type="html">&lt;img src=x onerror=alert(1)&gt;</media:title>"#,
        r"<media:title><img src=x onerror='alert(1)'/></media:title>",
    ] {
        let feed = atom(&format!(
            r#"<entry><id>1</id><title type="text"></title>{media}</entry>"#
        ))?;
        assert_no_handler(feed.entries[0].title.as_deref());
        assert_html(feed.entries[0].title_detail.as_ref());
    }
    Ok(())
}

#[test]
fn media_description_fallback_is_sanitized() -> Result<()> {
    let feed = atom(
        r#"<entry><id>1</id><summary type="text"></summary><media:description type="html">&lt;img src=x onerror=alert(1)&gt;</media:description></entry>"#,
    )?;
    let summary = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(summary.contains("<img"), "{summary}");
    assert_no_handler(Some(summary));
    assert_html(feed.entries[0].summary_detail.as_ref());
    Ok(())
}

#[test]
fn rss_media_fallback_is_sanitized() -> Result<()> {
    let media = r#"<media:title type="html">&lt;img src=x onerror=alert(1)&gt;</media:title><media:description type="html">&lt;img src=x onerror=alert(1)&gt;</media:description>"#;
    let feed = rss(&format!(
        "<item><title></title><description></description>{media}</item>"
    ))?;
    assert_no_handler(feed.entries[0].title.as_deref());
    assert_no_handler(feed.entries[0].summary.as_deref());
    Ok(())
}
