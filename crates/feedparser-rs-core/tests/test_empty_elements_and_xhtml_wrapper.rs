//! Regression tests for empty elements that discarded, added or blocked values (#619) and
//! content around the `<div>` wrapper of an xhtml construct (#620).

use feedparser_rs::{Entry, ParsedFeed, Result, TextType, parse};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:creativeCommons="http://backend.userland.com/creativeCommonsRssModule""#;

const DATE: &str = "2024-01-01T00:00:00Z";

fn atom(body: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {NS}>{body}</feed>"#).as_bytes())
}

fn atom_entry(body: &str) -> Result<Entry> {
    let mut feed = atom(&format!("<entry>{body}</entry>"))?;
    assert!(!feed.bozo, "{body}");
    Ok(feed.entries.remove(0))
}

fn rss(channel: &str) -> Result<ParsedFeed> {
    parse(format!(r#"<rss version="2.0" {NS}><channel>{channel}</channel></rss>"#).as_bytes())
}

fn rss_item(body: &str) -> Result<Entry> {
    Ok(rss(&format!("<item>{body}</item>"))?.entries.remove(0))
}

#[test]
fn empty_atom_entry_dates_keep_earlier_values() -> Result<()> {
    let entry = atom_entry(&format!(
        "<updated>{DATE}</updated><updated></updated><published>{DATE}</published><published></published><created>{DATE}</created><created></created>"
    ))?;
    for value in [&entry.updated_str, &entry.published_str, &entry.created_str] {
        assert_eq!(value.as_deref(), Some(DATE));
    }
    assert!(entry.updated.is_some() && entry.published.is_some() && entry.created.is_some());
    Ok(())
}

#[test]
fn empty_atom_updated_does_not_block_the_published_fallback() -> Result<()> {
    let entry = atom_entry(&format!("<updated></updated><published>{DATE}</published>"))?;
    assert_eq!(entry.updated_str.as_deref(), Some(DATE));
    assert_eq!(entry.updated, entry.published);
    Ok(())
}

#[test]
fn empty_atom_constructs_keep_earlier_values() -> Result<()> {
    let entry = atom_entry("<rights>r</rights><rights></rights><subtitle>s</subtitle><subtitle/>")?;
    assert_eq!(entry.rights.as_deref(), Some("r"));
    assert_eq!(entry.subtitle.as_deref(), Some("s"));
    let entry = atom_entry("<subtitle>s</subtitle><subtitle></subtitle>")?;
    assert_eq!(entry.subtitle.as_deref(), Some("s"));

    let feed = atom(&format!(
        "<title>t</title><title></title><id>i</id><id></id><subtitle>s</subtitle><subtitle></subtitle><rights>r</rights><rights></rights><updated>{DATE}</updated><updated></updated><published>{DATE}</published><published></published><icon>http://a/i</icon><icon></icon><logo>http://a/l</logo><logo></logo><generator>g</generator><generator></generator>"
    ))?
    .feed;
    assert_eq!(feed.title.as_deref(), Some("t"));
    assert_eq!(feed.id.as_deref(), Some("i"));
    assert_eq!(feed.subtitle.as_deref(), Some("s"));
    assert_eq!(feed.rights.as_deref(), Some("r"));
    assert_eq!(feed.updated_str.as_deref(), Some(DATE));
    assert_eq!(feed.published_str.as_deref(), Some(DATE));
    assert_eq!(feed.icon.as_deref(), Some("http://a/i"));
    assert_eq!(feed.logo.as_deref(), Some("http://a/l"));
    assert_eq!(feed.generator.as_deref(), Some("g"));
    Ok(())
}

#[test]
fn lone_empty_atom_id_adds_no_id_or_link() -> Result<()> {
    let entry = atom_entry("<id></id>")?;
    assert_eq!(entry.id, None);
    assert_eq!(entry.link, None);
    assert_eq!(entry.guidislink, None);
    assert_eq!(atom("<id></id>")?.feed.id, None);
    Ok(())
}

#[test]
fn empty_atom_dublin_core_and_content_add_nothing() -> Result<()> {
    let entry = atom_entry(
        "<dc:title></dc:title><dc:title>real</dc:title><dc:description></dc:description><dc:description>sum</dc:description>",
    )?;
    assert_eq!(entry.title.as_deref(), Some("real"));
    assert_eq!(entry.summary.as_deref(), Some("sum"));

    let entry = atom_entry(
        "<dc:creator></dc:creator><dc:contributor></dc:contributor><dc:subject></dc:subject><content:encoded></content:encoded>",
    )?;
    assert_eq!(entry.author, None);
    assert!(entry.authors.is_empty());
    assert!(entry.contributors.is_empty());
    assert!(entry.tags.is_empty());
    assert!(entry.content.is_empty());
    assert_eq!(entry.summary, None);
    Ok(())
}

#[test]
fn empty_atom_itunes_elements_keep_earlier_values() -> Result<()> {
    let entry = atom_entry(
        "<itunes:title>t</itunes:title><itunes:title></itunes:title><itunes:subtitle>s</itunes:subtitle><itunes:subtitle></itunes:subtitle><itunes:summary>m</itunes:summary><itunes:summary></itunes:summary><itunes:author>a</itunes:author><itunes:author></itunes:author><itunes:duration>9</itunes:duration><itunes:duration></itunes:duration><itunes:explicit>yes</itunes:explicit><itunes:explicit></itunes:explicit><itunes:episode>1</itunes:episode><itunes:episode></itunes:episode><itunes:season>2</itunes:season><itunes:season></itunes:season><itunes:episodeType>full</itunes:episodeType><itunes:episodeType></itunes:episodeType>",
    )?;
    let itunes = entry.itunes.unwrap_or_default();
    assert_eq!(itunes.title.as_deref(), Some("t"));
    assert_eq!(itunes.subtitle.as_deref(), Some("s"));
    assert_eq!(itunes.summary.as_deref(), Some("m"));
    assert_eq!(itunes.author.as_deref(), Some("a"));
    assert_eq!(itunes.duration.as_deref(), Some("9"));
    assert_eq!(itunes.explicit, Some(true));
    assert_eq!(itunes.episode.as_deref(), Some("1"));
    assert_eq!(itunes.season.as_deref(), Some("2"));
    assert_eq!(itunes.episode_type.as_deref(), Some("full"));

    let entry = atom_entry("<itunes:author></itunes:author>")?;
    assert_eq!(entry.author, None);
    assert!(entry.authors.is_empty());
    Ok(())
}

#[test]
fn empty_rss10_channel_elements_keep_earlier_values() -> Result<()> {
    let feed = parse(
        br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/"><channel><title>t</title><title></title><link>http://l</link><link></link><description>d</description><description></description></channel></rdf:RDF>"#,
    )?
    .feed;
    assert_eq!(feed.title.as_deref(), Some("t"));
    assert_eq!(feed.link.as_deref(), Some("http://l"));
    assert_eq!(feed.links.len(), 1);
    assert_eq!(feed.subtitle.as_deref(), Some("d"));
    Ok(())
}

#[test]
fn empty_rss_channel_elements_keep_or_yield_to_values() -> Result<()> {
    let feed = rss("<dc:title></dc:title><dc:title>real</dc:title>")?.feed;
    assert_eq!(feed.title.as_deref(), Some("real"));
    let feed = rss("<title/><title></title><dc:title>real</dc:title>")?.feed;
    assert_eq!(feed.title.as_deref(), Some("real"));
    assert_eq!(
        feed.title_detail.as_ref().map(|d| d.content_type),
        Some(TextType::Text)
    );

    let feed = rss(
        "<ttl>60</ttl><ttl></ttl><docs>d</docs><docs></docs><creativeCommons:license>l</creativeCommons:license><creativeCommons:license></creativeCommons:license>",
    )?
    .feed;
    assert_eq!(feed.ttl.as_deref(), Some("60"));
    assert_eq!(feed.docs.as_deref(), Some("d"));
    assert_eq!(feed.license.as_deref(), Some("l"));
    Ok(())
}

#[test]
fn empty_rss_item_elements_keep_or_yield_to_values() -> Result<()> {
    let entry =
        rss_item("<itunes:explicit>yes</itunes:explicit><itunes:explicit></itunes:explicit>")?;
    assert_eq!(entry.itunes.and_then(|it| it.explicit), Some(true));

    let entry = rss_item("<dc:rights/><dc:rights>r</dc:rights>")?;
    assert_eq!(entry.rights.as_deref(), Some("r"));
    assert_eq!(entry.dc_rights.as_deref(), Some("r"));

    let entry =
        rss_item("<title/><dc:title>t</dc:title><description/><dc:description>d</dc:description>")?;
    assert_eq!(entry.title.as_deref(), Some("t"));
    assert_eq!(
        entry.title_detail.as_ref().map(|d| d.content_type),
        Some(TextType::Text)
    );
    assert_eq!(entry.summary.as_deref(), Some("d"));
    assert_eq!(
        entry.summary_detail.as_ref().map(|d| d.content_type),
        Some(TextType::Text)
    );
    Ok(())
}

#[test]
fn content_around_the_xhtml_wrapper_is_kept_and_sets_bozo() -> Result<()> {
    for (body, kept) in [
        ("lost text<div>x</div>", "lost text<div>x</div>"),
        // #640: a self-closed element is written as an empty pair, not left to the sanitizer.
        ("<div/><p>y</p>", "<div></div><p>y</p>"),
        ("<div>x</div>tail", "<div>x</div>tail"),
        ("<div>a</div><div>b</div>", "<div>a</div><div>b</div>"),
        ("Hello <b>World</b> again", "Hello <b>World</b> again"),
        ("just text", "just text"),
        ("<p/>", "<p></p>"),
        ("<div>x</div><div/>", "<div>x</div><div></div>"),
        ("<div>x</div>&bogus;", "<div>x</div>&amp;bogus;"),
        ("<div>x</div>&amp;", "<div>x</div>&amp;"),
    ] {
        let feed = atom(&format!(
            r#"<entry><content type="xhtml">{body}</content><id>i</id></entry>"#
        ))?;
        assert!(feed.bozo, "{body}");
        assert_eq!(feed.entries[0].content[0].value, kept, "{body}");
        assert_eq!(feed.entries[0].id.as_deref(), Some("i"), "{body}");
    }
    Ok(())
}

#[test]
fn elements_after_the_xhtml_wrapper_do_not_become_entry_fields() -> Result<()> {
    let feed = atom(
        r#"<entry><title>t</title><content type="xhtml"><div>x</div><title>injected</title><id>bad</id></content><id>i</id></entry>"#,
    )?;
    assert!(feed.bozo);
    assert_eq!(feed.entries[0].title.as_deref(), Some("t"));
    assert_eq!(feed.entries[0].id.as_deref(), Some("i"));
    assert_eq!(feed.entries.len(), 1);

    let feed = atom(
        r#"<title>t</title><subtitle type="xhtml"><div/><title>injected</title></subtitle><id>i</id>"#,
    )?;
    assert!(feed.bozo);
    assert_eq!(feed.feed.title.as_deref(), Some("t"));
    assert_eq!(feed.feed.id.as_deref(), Some("i"));
    Ok(())
}

#[test]
fn whitespace_and_comments_around_the_xhtml_wrapper_are_clean() -> Result<()> {
    for body in [
        "\n  <div>x</div>\n  ",
        "<!-- a --><div>x</div><!-- b -->",
        "&#32;<div>x</div>&#160;&#xA;",
        "<![CDATA[ ]]><div>x</div><![CDATA[\n]]>",
    ] {
        let entry = atom_entry(&format!(r#"<content type="xhtml">{body}</content>"#))?;
        assert_eq!(entry.content[0].value, "x", "{body}");
    }
    Ok(())
}

#[test]
fn unresolved_entity_in_atom_content_encoded_is_attributed_to_the_entry() -> Result<()> {
    let feed = atom("<entry><content:encoded>a &bogus; b</content:encoded></entry>")?;
    assert!(feed.bozo);
    assert_eq!(
        feed.bozo_exception.as_deref(),
        Some("Unresolvable entity in text")
    );
    Ok(())
}

const ITUNES_VALUES: [&str; 5] = ["duration", "explicit", "episode", "season", "episodeType"];

#[test]
fn lone_empty_itunes_values_create_no_itunes_object() -> Result<()> {
    for name in ITUNES_VALUES {
        for body in [
            format!("<itunes:{name}/>"),
            format!("<itunes:{name}></itunes:{name}>"),
        ] {
            assert!(atom_entry(&body)?.itunes.is_none(), "atom {body}");
            assert!(rss_item(&body)?.itunes.is_none(), "rss {body}");
        }
    }
    Ok(())
}

#[test]
fn unresolved_entity_in_itunes_values_is_attributed_to_the_entry() -> Result<()> {
    for name in ITUNES_VALUES {
        let body = format!("<itunes:{name}>&bogus;</itunes:{name}>");
        for feed in [
            atom(&format!("<entry>{body}</entry>"))?,
            rss(&format!("<item>{body}</item>"))?,
        ] {
            assert!(feed.bozo, "{body}");
            assert_eq!(
                feed.bozo_exception.as_deref(),
                Some("Unresolvable entity in text"),
                "{body}"
            );
        }
    }
    Ok(())
}

#[test]
fn document_cut_off_around_the_xhtml_wrapper_keeps_what_was_read() -> Result<()> {
    for (body, kept) in [
        (r#"<content type="xhtml"><div>x"#, Some("x")),
        (r#"<content type="xhtml"><div>x<b>y"#, Some("x<b>y</b>")),
        (r#"<content type="xhtml">lead"#, Some("lead")),
        (r#"<content type="xhtml">"#, Some("")),
    ] {
        let feed = parse(
            format!(r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>i</id>{body}"#)
                .as_bytes(),
        )?;
        assert!(feed.bozo, "{body}");
        let entry = &feed.entries[0];
        assert_eq!(entry.id.as_deref(), Some("i"), "{body}");
        assert_eq!(
            entry.content.first().map(|c| c.value.as_str()),
            kept,
            "{body}"
        );
    }
    Ok(())
}
