//! Acceptance tests for #801: for a URL that an element holds once, a blank value never
//! replaces a non-blank one, and containers are kept or replaced whole.

use feedparser_rs::{ParsedFeed, Result, parse};

const GOOD: &str = "http://e.com/good";
const BAD: &str = "javascript:x";

const NS: &str = "xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:wfw=\"http://wellformedweb.org/CommentAPI/\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\" \
    xmlns:podcast=\"https://podcastindex.org/namespace/1.0\"";

fn rss(channel: &str) -> String {
    format!("<rss version=\"2.0\" {NS}><channel><title>t</title>{channel}</channel></rss>")
}

fn item(body: &str) -> String {
    rss(&format!("<item><guid>g</guid>{body}</item>"))
}

fn atom(body: &str) -> String {
    format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><title>t</title>{body}</feed>")
}

fn entry(body: &str) -> String {
    atom(&format!("<entry><id>urn:e</id>{body}</entry>"))
}

/// One `<tag>` element per value.
fn each(tag: &str, values: &[&str]) -> String {
    values
        .iter()
        .map(|v| format!("<{tag}>{v}</{tag}>"))
        .collect::<Vec<_>>()
        .concat()
}

/// A URL field that an element holds once.
struct Field {
    name: &'static str,
    document: fn(&[&str]) -> String,
    get: fn(&ParsedFeed) -> Option<&str>,
}

const FIELDS: &[Field] = &[
    Field {
        name: "docs",
        document: |v| rss(&each("docs", v)),
        get: |f| f.feed.docs.as_deref(),
    },
    Field {
        name: "item comments",
        document: |v| item(&each("comments", v)),
        get: |f| f.entries.first()?.comments.as_deref(),
    },
    Field {
        name: "item wfw:commentRss",
        document: |v| item(&each("wfw:commentRss", v)),
        get: |f| f.entries.first()?.wfw_comment_rss.as_deref(),
    },
    Field {
        name: "entry wfw:commentRss",
        document: |v| entry(&each("wfw:commentRss", v)),
        get: |f| f.entries.first()?.wfw_comment_rss.as_deref(),
    },
    Field {
        name: "itunes:new-feed-url",
        document: |v| rss(&each("itunes:new-feed-url", v)),
        get: |f| f.feed.itunes.as_ref()?.new_feed_url.as_deref(),
    },
    Field {
        name: "atom icon",
        document: |v| atom(&each("icon", v)),
        get: |f| f.feed.icon.as_deref(),
    },
    Field {
        name: "atom logo",
        document: |v| atom(&each("logo", v)),
        get: |f| f.feed.logo.as_deref(),
    },
    Field {
        name: "image link",
        document: |v| {
            rss(&format!(
                "<image><url>http://e.com/i.png</url>{}</image>",
                each("link", v)
            ))
        },
        get: |f| f.feed.image.as_ref()?.link.as_deref(),
    },
    Field {
        name: "textInput link",
        document: |v| {
            rss(&format!(
                "<textInput><title>s</title>{}</textInput>",
                each("link", v)
            ))
        },
        get: |f| f.feed.textinput.as_ref()?.link.as_deref(),
    },
    Field {
        name: "channel license",
        document: |v| rss(&each("license", v)),
        get: |f| f.feed.license.as_deref(),
    },
    Field {
        name: "item license",
        document: |v| item(&each("license", v)),
        get: |f| f.entries.first()?.license.as_deref(),
    },
    Field {
        name: "atom feed author uri",
        document: |v| {
            atom(&format!(
                "<author><name>n</name>{}</author>",
                each("uri", v)
            ))
        },
        get: |f| f.feed.author_detail.as_ref()?.uri.as_deref(),
    },
    Field {
        name: "atom entry contributor uri",
        document: |v| {
            entry(&format!(
                "<contributor><name>n</name>{}</contributor>",
                each("uri", v)
            ))
        },
        get: |f| f.entries.first()?.contributors.first()?.uri.as_deref(),
    },
];

/// Asserts that every field holds `expected` after its elements take `values` in order.
fn assert_every_field(values: &[&str], expected: &str) -> Result<()> {
    let mut wrong = Vec::new();
    for field in FIELDS {
        let feed = parse((field.document)(values).as_bytes())?;
        let found = (field.get)(&feed);
        if found != Some(expected) {
            wrong.push(format!("{}: {found:?}", field.name));
        }
    }
    assert!(wrong.is_empty(), "{values:?}: {wrong:#?}");
    Ok(())
}

#[test]
fn parse_keeps_a_good_url_over_a_later_rejected_one() -> Result<()> {
    assert_every_field(&[GOOD, BAD], GOOD)
}

#[test]
fn parse_keeps_a_good_url_over_a_later_empty_one() -> Result<()> {
    assert_every_field(&[GOOD, ""], GOOD)
}

#[test]
fn parse_replaces_a_rejected_url_with_a_later_good_one() -> Result<()> {
    // Regression guard.
    assert_every_field(&[BAD, GOOD], GOOD)
}

#[test]
fn parse_stores_a_lone_rejected_url_as_empty() -> Result<()> {
    // Regression guard.
    assert_every_field(&[BAD], "")
}

fn parsed_channel(body: &str) -> Result<ParsedFeed> {
    parse(rss(body).as_bytes())
}

const FIRST_IMAGE: &str = "<image xml:base=\"http://one.org/\"><url>http://e.com/good</url>\
    <title>A</title><link>http://e.com/a</link>\
    <description>&lt;a href=\"p\"&gt;d&lt;/a&gt;</description></image>";

#[test]
fn parse_keeps_a_whole_image_over_a_later_one_with_a_blank_url() -> Result<()> {
    for url in ["<url>javascript:x</url>", "<url></url>", "<url/>"] {
        let feed = parsed_channel(&format!(
            "{FIRST_IMAGE}<image xml:base=\"http://two.org/\">{url}<title>B</title>\
             <link>http://e.com/b</link>\
             <description>&lt;a href=\"q\"&gt;e&lt;/a&gt;</description></image>"
        ))?;
        let image = feed.feed.image.as_ref();
        assert_eq!(image.map(|i| i.url.as_str()), Some(GOOD), "{url}");
        assert_eq!(image.and_then(|i| i.title.as_deref()), Some("A"), "{url}");
        assert_eq!(
            image.and_then(|i| i.link.as_deref()),
            Some("http://e.com/a"),
            "{url}"
        );
        let description = image
            .and_then(|i| i.description.as_deref())
            .unwrap_or_default();
        assert!(description.contains("http://one.org/p"), "{description}");
    }
    Ok(())
}

#[test]
fn parse_keeps_the_earlier_url_inside_one_image() -> Result<()> {
    for later in ["<url/>", "<url></url>", "<url>javascript:x</url>"] {
        let feed = parsed_channel(&format!("<image><url>{GOOD}</url>{later}</image>"))?;
        assert_eq!(
            feed.feed.image.as_ref().map(|i| i.url.as_str()),
            Some(GOOD),
            "{later}"
        );
    }
    Ok(())
}

#[test]
fn parse_keeps_a_whole_text_input_over_a_later_one_with_a_blank_link() -> Result<()> {
    for link in ["javascript:x", ""] {
        let feed = parsed_channel(&format!(
            "<textInput xml:base=\"http://one.org/\"><title>A</title><name>a</name>\
             <description>&lt;a href=\"p\"&gt;d&lt;/a&gt;</description>\
             <link>{GOOD}</link></textInput>\
             <textInput xml:base=\"http://two.org/\"><title>B</title><name>b</name>\
             <description>&lt;a href=\"q\"&gt;e&lt;/a&gt;</description>\
             <link>{link}</link></textInput>"
        ))?;
        let input = feed.feed.textinput.as_ref();
        assert_eq!(input.and_then(|i| i.link.as_deref()), Some(GOOD), "{link}");
        assert_eq!(input.and_then(|i| i.title.as_deref()), Some("A"), "{link}");
        assert_eq!(input.and_then(|i| i.name.as_deref()), Some("a"), "{link}");
        let description = input
            .and_then(|i| i.description.as_deref())
            .unwrap_or_default();
        assert!(
            description.contains("href=\"http://one.org/p\""),
            "{description}"
        );
    }
    Ok(())
}

#[test]
fn parse_keeps_a_whole_generator_over_a_later_one_with_a_blank_uri() -> Result<()> {
    for uri in [BAD, ""] {
        let feed = parse(
            atom(&format!(
                "<generator uri=\"{GOOD}\">A</generator><generator uri=\"{uri}\">B</generator>"
            ))
            .as_bytes(),
        )?;
        assert_eq!(feed.feed.generator.as_deref(), Some("A"), "{uri}");
        let detail = feed.feed.generator_detail.as_ref();
        assert_eq!(detail.map(|g| g.name.as_str()), Some("A"), "{uri}");
        assert_eq!(detail.and_then(|g| g.href.as_deref()), Some(GOOD), "{uri}");
    }
    Ok(())
}

#[test]
fn parse_keeps_whole_chapters_over_later_ones_with_a_rejected_url() -> Result<()> {
    let feed = parse(
        item(&format!(
            "<podcast:chapters url=\"{GOOD}\" type=\"application/json+chapters\"/>\
             <podcast:chapters url=\"{BAD}\" type=\"application/xml+chapters\"/>"
        ))
        .as_bytes(),
    )?;
    let chapters = feed.entries[0]
        .podcast
        .as_ref()
        .and_then(|p| p.chapters.as_ref());
    assert_eq!(chapters.map(|c| c.url.as_str()), Some(GOOD));
    assert_eq!(
        chapters.map(|c| c.type_.as_str()),
        Some("application/json+chapters")
    );
    Ok(())
}

#[test]
fn parse_keeps_a_whole_source_over_a_later_one_with_a_blank_url() -> Result<()> {
    for url in [BAD, ""] {
        let feed = parse(
            item(&format!(
                "<source url=\"{GOOD}\">A</source><source url=\"{url}\">B</source>"
            ))
            .as_bytes(),
        )?;
        let source = feed.entries[0].source.as_ref();
        assert_eq!(source.and_then(|s| s.href.as_deref()), Some(GOOD), "{url}");
        assert_eq!(source.and_then(|s| s.title.as_deref()), Some("A"), "{url}");
    }
    Ok(())
}

#[test]
fn parse_keeps_a_good_media_copyright_over_a_later_blank_one() -> Result<()> {
    for later in [
        "<media:copyright url=\"javascript:x\">b</media:copyright>",
        "<media:copyright url=\"\"/>",
        "<media:copyright>b</media:copyright>",
    ] {
        let feed = parse(
            item(&format!(
                "<media:copyright url=\"{GOOD}\">a</media:copyright>{later}"
            ))
            .as_bytes(),
        )?;
        let url = feed.entries[0]
            .media_copyright
            .as_ref()
            .and_then(|c| c.url.as_deref());
        assert_eq!(url, Some(GOOD), "{later}");
    }
    Ok(())
}
