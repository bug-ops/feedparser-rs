//! #683: no URL-valued output field carries an unacceptable URI scheme.

use feedparser_rs::{ParseOptions, ParsedFeed, Result, parse, parse_with_options};

const MARK: &str = "urlmark";

const NS: &str = r#"xmlns:atom="http://www.w3.org/2005/Atom" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:media="http://search.yahoo.com/mrss/" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:wfw="http://wellformedweb.org/CommentAPI/" xmlns:cc="http://creativecommons.org/ns#" xmlns:creativeCommons="http://backend.userland.com/creativeCommonsRssModule" xmlns:thr="http://purl.org/syndication/thread/1.0""#;

fn rss(channel: &str) -> String {
    format!("<rss version=\"2.0\" {NS}><channel>{channel}</channel></rss>")
}

fn rss_item(body: &str) -> String {
    rss(&format!("<item>{body}</item>"))
}

fn atom(body: &str) -> String {
    format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}>{body}</feed>")
}

fn atom_entry(body: &str) -> String {
    atom(&format!("<entry>{body}</entry>"))
}

fn json(body: &str) -> String {
    format!(r#"{{"version":"https://jsonfeed.org/version/1.1","title":"t",{body}}}"#)
}

/// One document per URL field, with `@` standing for the URL.
fn documents() -> Vec<(&'static str, String)> {
    vec![
        ("rss feed link", rss("<link>@</link>")),
        ("rss docs", rss("<docs>@</docs>")),
        ("rss image url", rss("<image><url>@</url></image>")),
        (
            "rss image link",
            rss("<image><url>http://a/i</url><link>@</link></image>"),
        ),
        (
            "rss textinput link",
            rss("<textInput><link>@</link></textInput>"),
        ),
        ("rss item link", rss_item("<link>@</link>")),
        (
            "rss enclosure",
            rss_item("<enclosure url=\"@\" type=\"a/b\" length=\"1\"/>"),
        ),
        ("rss comments", rss_item("<comments>@</comments>")),
        ("rss source url", rss_item("<source url=\"@\">s</source>")),
        (
            "wfw commentRss",
            rss_item("<wfw:commentRss>@</wfw:commentRss>"),
        ),
        (
            "creativeCommons license",
            rss_item("<creativeCommons:license>@</creativeCommons:license>"),
        ),
        ("atom cc license", atom_entry("<cc:license>@</cc:license>")),
        ("itunes feed image", rss("<itunes:image href=\"@\"/>")),
        (
            "itunes new-feed-url",
            rss("<itunes:new-feed-url>@</itunes:new-feed-url>"),
        ),
        ("itunes item image", rss_item("<itunes:image href=\"@\"/>")),
        ("media thumbnail", rss_item("<media:thumbnail url=\"@\"/>")),
        ("media content", rss_item("<media:content url=\"@\"/>")),
        (
            "media copyright",
            rss_item("<media:copyright url=\"@\">c</media:copyright>"),
        ),
        (
            "podcast transcript",
            rss_item("<podcast:transcript url=\"@\" type=\"text/vtt\"/>"),
        ),
        (
            "podcast chapters",
            rss_item("<podcast:chapters url=\"@\" type=\"a/b\"/>"),
        ),
        (
            "podcast funding",
            rss("<podcast:funding url=\"@\">f</podcast:funding>"),
        ),
        (
            "podcast person",
            rss_item("<podcast:person img=\"@\" href=\"@\">p</podcast:person>"),
        ),
        ("atom feed link", atom("<link href=\"@\"/>")),
        ("atom icon", atom("<icon>@</icon>")),
        ("atom logo", atom("<logo>@</logo>")),
        (
            "atom generator uri",
            atom("<generator uri=\"@\">g</generator>"),
        ),
        (
            "atom author uri",
            atom("<author><name>n</name><uri>@</uri></author>"),
        ),
        (
            "atom contributor uri",
            atom_entry("<contributor><name>n</name><uri>@</uri></contributor>"),
        ),
        ("atom entry link", atom_entry("<link href=\"@\"/>")),
        (
            "atom content src",
            atom_entry("<content type=\"text/html\" src=\"@\"/>"),
        ),
        (
            "atom source link",
            atom_entry("<source><link href=\"@\"/></source>"),
        ),
        (
            "json home_page_url",
            json(r#""home_page_url":"@","items":[]"#),
        ),
        ("json next_url", json(r#""next_url":"@","items":[]"#)),
        ("json icon", json(r#""icon":"@","items":[]"#)),
        ("json favicon", json(r#""favicon":"@","items":[]"#)),
        (
            "json author avatar",
            json(r#""authors":[{"name":"n","avatar":"@","url":"@"}],"items":[]"#),
        ),
        ("json item url", json(r#""items":[{"id":"1","url":"@"}]"#)),
        (
            "json external_url",
            json(r#""items":[{"id":"1","external_url":"@"}]"#),
        ),
        ("json image", json(r#""items":[{"id":"1","image":"@"}]"#)),
        (
            "json attachment",
            json(r#""items":[{"id":"1","attachments":[{"url":"@","mime_type":"a/b"}]}]"#),
        ),
    ]
}

/// Debug output of the fields that can hold URLs, without identifiers or raw extensions.
fn dump(feed: &ParsedFeed) -> String {
    format!("{:?}{:?}", feed.feed, feed.entries)
}

fn leaks(options: &ParseOptions, url: &str, needle: &str) -> Result<Vec<&'static str>> {
    let mut found = Vec::new();
    for (name, document) in documents() {
        let feed = parse_with_options(document.replace('@', url).as_bytes(), options)?;
        if dump(&feed).contains(needle) {
            found.push(name);
        }
    }
    Ok(found)
}

fn options(sanitize_html: bool, resolve_relative_uris: bool) -> ParseOptions {
    let mut options = ParseOptions::default();
    options.sanitize_html = sanitize_html;
    options.resolve_relative_uris = resolve_relative_uris;
    options
}

#[test]
fn parse_every_url_field_is_populated_by_the_control_documents() -> Result<()> {
    let populated = leaks(&ParseOptions::default(), "https://ok.example/urlmark", MARK)?;
    assert_eq!(
        populated.len(),
        documents().len(),
        "only populated: {populated:?}"
    );
    Ok(())
}

#[test]
fn parse_javascript_urls_are_blanked() -> Result<()> {
    let found = leaks(
        &ParseOptions::default(),
        "javascript:urlmark",
        "javascript:",
    )?;
    assert_eq!(found, Vec::<&str>::new());
    Ok(())
}

#[test]
fn parse_data_and_vbscript_urls_are_blanked() -> Result<()> {
    for url in [
        "data:text/html,urlmark",
        "vbscript:urlmark",
        " JaVa&#9;Script:urlmark",
    ] {
        let found = leaks(&ParseOptions::default(), url, MARK)?;
        let found: Vec<_> = found
            .into_iter()
            .filter(|name| !(url.contains('&') && name.starts_with("json")))
            .collect();
        assert_eq!(found, Vec::<&str>::new(), "{url}");
    }
    Ok(())
}

#[test]
fn parse_urls_are_blanked_without_sanitization_and_resolution() -> Result<()> {
    for opts in [
        options(false, true),
        options(true, false),
        ParseOptions::permissive(),
    ] {
        let found = leaks(&opts, "javascript:urlmark", "javascript:")?;
        assert_eq!(found, Vec::<&str>::new());
    }
    Ok(())
}

#[test]
fn parse_blanked_links_keep_their_items() -> Result<()> {
    let feed = parse(rss_item("<title>A</title><link>javascript:x</link>").as_bytes())?;
    assert_eq!(feed.entries.len(), 1);
    assert!(
        feed.entries[0]
            .link
            .as_deref()
            .unwrap_or_default()
            .is_empty()
    );
    Ok(())
}

#[test]
fn parse_acceptable_and_relative_urls_are_untouched() -> Result<()> {
    for url in [
        "tel:+1",
        "mailto:a@b.c",
        "ftp://a/f",
        "/rel/path",
        "https://a/x",
    ] {
        let feed = parse_with_options(
            rss_item(&format!("<link>{url}</link>")).as_bytes(),
            &options(true, false),
        )?;
        assert_eq!(feed.entries[0].link.as_deref(), Some(url));
    }
    Ok(())
}
