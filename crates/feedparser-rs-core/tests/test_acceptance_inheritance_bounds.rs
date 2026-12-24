//! Acceptance tests for the size caps on feed values inherited by entries
//! (language 64 B, base URL 512 B, authors 2048 B) and for `skipDays` values.

use feedparser_rs::util::base_url::BaseUrlContext;
use feedparser_rs::{Entry, Link, ParsedFeed, Result, parse};
use std::fmt::Write as _;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const MAX_LANGUAGE: usize = 64;
const MAX_BASE: usize = 512;
const MAX_AUTHORS: usize = 2048;

const ATOM_NS: &str = "http://www.w3.org/2005/Atom";
const JSON_11: &str = "https://jsonfeed.org/version/1.1";

fn atom(feed_attributes: &str, content: &str) -> String {
    format!(r#"<feed xmlns="{ATOM_NS}" {feed_attributes}>{content}</feed>"#)
}

fn rss(channel_attributes: &str, channel: &str) -> String {
    format!(r#"<rss version="2.0"><channel {channel_attributes}>{channel}</channel></rss>"#)
}

fn json(members: &str, items: &str) -> String {
    format!(r#"{{"version":"{JSON_11}","title":"t",{members}"items":[{items}]}}"#)
}

fn parse_clean(data: &str) -> Result<ParsedFeed> {
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert!(!feed.entries.is_empty());
    Ok(feed)
}

// ── Memory ──────────────────────────────────────────────────────────────────

// Uncapped, the smallest shape (60 kB value) peaks at about twice `PEAK_LIMIT`.
const ENTRIES: usize = 250;
const PEAK_LIMIT: usize = 16 * 1024 * 1024;
const LINK_ENTRIES: usize = 100;

/// Peak heap growth while parsing `data`, with the number of entries parsed.
fn peak_bytes(data: &str) -> Result<(usize, usize)> {
    let profiler = dhat::Profiler::builder()
        .testing()
        .trim_backtraces(Some(4))
        .build();
    let feed = parse(data.as_bytes())?;
    let peak = dhat::HeapStats::get().max_bytes;
    let entries = feed.entries.len();
    drop(feed);
    drop(profiler);
    Ok((peak, entries))
}

fn inherited_value_shapes() -> [(&'static str, String); 7] {
    let large = "a".repeat(1024 * 1024);
    let medium = "a".repeat(60_000);
    let json_items = vec![r#"{"id":"1","title":"t","content_text":"c"}"#; ENTRIES].join(",");
    let atom_entries = "<entry><title>t</title><summary>s</summary></entry>".repeat(ENTRIES);
    let rss_items = "<item><title>t</title><description>d</description></item>".repeat(ENTRIES);

    [
        (
            "json author name",
            json(
                &format!(r#""authors":[{{"name":"{large}"}}],"#),
                &json_items,
            ),
        ),
        (
            "json author extension",
            json(
                &format!(r#""authors":[{{"name":"a","_x":"{medium}"}}],"#),
                &json_items,
            ),
        ),
        (
            "atom author name",
            atom(
                "",
                &format!("<author><name>{large}</name></author>{atom_entries}"),
            ),
        ),
        (
            "rss channel link",
            rss(
                "",
                &format!("<link>http://a.example/{large}</link>{rss_items}"),
            ),
        ),
        (
            "json language",
            json(&format!(r#""language":"{large}","#), &json_items),
        ),
        (
            "rss xml:lang",
            rss(&format!(r#"xml:lang="{medium}""#), &rss_items),
        ),
        (
            "atom xml:base",
            atom(
                &format!(r#"xml:base="http://a.example/{medium}/""#),
                &atom_entries,
            ),
        ),
    ]
}

/// Large members the JSON Feed parser never reads; a full DOM costs over 16 bytes per
/// input byte here, which exceeds `PEAK_LIMIT`.
fn unread_member_shapes() -> [(&'static str, String); 3] {
    let zeros = format!("[{}0]", "0,".repeat(1024 * 1024));
    let item = r#"{"id":"1"}"#;
    let items = vec![item; ENTRIES].join(",");
    let rest = vec![item; ENTRIES - 1].join(",");

    [
        (
            "unknown feed member",
            json(&format!(r#""x":{zeros},"#), &items),
        ),
        (
            "mistyped feed member",
            json(&format!(r#""description":{zeros},"#), &items),
        ),
        (
            "unknown item member",
            json("", &format!(r#"{{"id":"1","x":{zeros}}},{rest}"#)),
        ),
    ]
}

/// Relative links resolved against a base just under the cap.
///
/// Each `<link href="x"/>` is 16 input bytes and yields one resolved URL of at
/// most `MAX_BASE + 1` bytes plus one `Link` slot (doubled for `Vec` growth).
/// That per-link cost, rounded up to 64 bytes per input byte, bounds the peak.
fn resolved_links_shape() -> (String, usize) {
    const LINK: &str = r#"<link href="x"/>"#;
    const PER_INPUT_BYTE: usize = 64;
    const { assert!(MAX_BASE + 1 + 2 * size_of::<Link>() <= PER_INPUT_BYTE * LINK.len()) };

    let prefix = "http://a.example/";
    let base = format!("{prefix}{}/", "a".repeat(MAX_BASE - prefix.len() - 2));
    let entry = format!("<entry>{}</entry>", LINK.repeat(50));
    let data = atom(
        &format!(r#"xml:base="{base}""#),
        &entry.repeat(LINK_ENTRIES),
    );
    let limit = PER_INPUT_BYTE * data.len();
    (data, limit)
}

// One test: dhat allows a single profiler per process.
#[test]
fn test_peak_heap_is_proportional_to_input() -> Result<()> {
    let mut over = Vec::new();

    for (name, data) in inherited_value_shapes()
        .into_iter()
        .chain(unread_member_shapes())
    {
        let (peak, entries) = peak_bytes(&data)?;
        assert_eq!(entries, ENTRIES, "{name}");
        if peak >= PEAK_LIMIT {
            over.push(format!(
                "{name}: peak {peak} for {} input bytes",
                data.len()
            ));
        }
    }

    let (data, limit) = resolved_links_shape();
    let (peak, entries) = peak_bytes(&data)?;
    assert_eq!(entries, LINK_ENTRIES, "resolved links");
    if peak >= limit {
        over.push(format!("resolved links: peak {peak}, limit {limit}"));
    }

    assert!(over.is_empty(), "{over:#?}");
    Ok(())
}

// ── Language ────────────────────────────────────────────────────────────────

/// Every language value the parser attaches to the feed and its first entry.
fn languages(feed: &ParsedFeed) -> [(&'static str, Option<&str>); 4] {
    let entry = &feed.entries[0];
    [
        ("feed", feed.feed.language.as_deref()),
        (
            "entry title_detail",
            entry
                .title_detail
                .as_ref()
                .and_then(|detail| detail.language.as_deref()),
        ),
        (
            "entry summary_detail",
            entry
                .summary_detail
                .as_ref()
                .and_then(|detail| detail.language.as_deref()),
        ),
        (
            "entry content",
            entry
                .content
                .first()
                .and_then(|content| content.language.as_deref()),
        ),
    ]
}

fn language_documents(tag: &str) -> [(&'static str, String); 3] {
    let item = "<item><title>t</title><description>d</description></item>";
    let entry = "<entry><title>t</title><summary>s</summary><content>c</content></entry>";
    [
        ("rss", rss(&format!(r#"xml:lang="{tag}""#), item)),
        ("atom", atom(&format!(r#"xml:lang="{tag}""#), entry)),
        (
            "json",
            json(
                &format!(r#""language":"{tag}","#),
                r#"{"id":"1","title":"t","summary":"s","content_text":"c"}"#,
            ),
        ),
    ]
}

#[test]
fn test_language_at_cap_is_inherited() -> Result<()> {
    let tag = "a".repeat(MAX_LANGUAGE);
    for (name, data) in language_documents(&tag) {
        let feed = parse_clean(&data)?;
        let title = languages(&feed)[1].1;
        assert_eq!(title, Some(tag.as_str()), "{name}");
    }
    Ok(())
}

#[test]
fn test_language_over_cap_is_absent_everywhere() -> Result<()> {
    let tag = "a".repeat(MAX_LANGUAGE + 1);
    for (name, data) in language_documents(&tag) {
        let feed = parse_clean(&data)?;
        for (field, language) in languages(&feed) {
            assert_eq!(language, None, "{name} {field}");
        }
        assert_eq!(feed.entries[0].language, None, "{name} entry");
    }
    Ok(())
}

#[test]
fn test_json_item_language_cap() -> Result<()> {
    for (length, kept) in [(MAX_LANGUAGE, true), (MAX_LANGUAGE + 1, false)] {
        let tag = "a".repeat(length);
        let feed = parse_clean(&json(
            "",
            &format!(r#"{{"id":"1","title":"t","language":"{tag}"}}"#),
        ))?;
        let expected = kept.then_some(tag.as_str());
        assert_eq!(feed.entries[0].language.as_deref(), expected, "{length}");
        assert_eq!(languages(&feed)[1].1, expected, "{length}");
    }
    Ok(())
}

// ── Base URL ────────────────────────────────────────────────────────────────

/// An absolute URL of exactly `length` bytes ending in `/`.
fn base_of(length: usize) -> String {
    let prefix = "http://a.example/";
    format!("{prefix}{}/", "a".repeat(length - prefix.len() - 1))
}

const OUTER: &str = "http://outer.example/";

fn entry_link(feed_attributes: &str, xml_base: &str) -> Result<Option<String>> {
    let data = atom(
        feed_attributes,
        &format!(r#"<entry xml:base="{xml_base}"><link href="x"/></entry>"#),
    );
    Ok(parse_clean(&data)?.entries[0]
        .link
        .as_deref()
        .map(String::from))
}

#[test]
fn test_xml_base_at_cap_is_used() -> Result<()> {
    let base = base_of(MAX_BASE);
    assert_eq!(base.len(), MAX_BASE);
    assert_eq!(entry_link("", &base)?, Some(format!("{base}x")));
    Ok(())
}

#[test]
fn test_xml_base_over_cap_is_ignored() -> Result<()> {
    let base = base_of(MAX_BASE + 1);
    assert_eq!(entry_link("", &base)?.as_deref(), Some("x"));
    assert_eq!(
        entry_link(&format!(r#"xml:base="{OUTER}""#), &base)?,
        Some(format!("{OUTER}x"))
    );
    Ok(())
}

#[test]
fn test_xml_base_cap_applies_to_resolved_value() -> Result<()> {
    let outer = base_of(MAX_BASE - 10);
    let relative = "b".repeat(20);
    assert_eq!(
        entry_link(&format!(r#"xml:base="{outer}""#), &format!("{relative}/"))?,
        Some(format!("{outer}x"))
    );
    Ok(())
}

#[test]
fn test_rss_channel_link_base_cap() -> Result<()> {
    for (length, used) in [(MAX_BASE, true), (MAX_BASE + 1, false)] {
        let link = base_of(length);
        let data = rss(
            "",
            &format!("<link>{link}</link><item><title>t</title></item>"),
        );
        let feed = parse_clean(&data)?;
        assert_eq!(feed.feed.link.as_deref(), Some(link.as_str()), "{length}");
        let base = feed.entries[0]
            .title_detail
            .as_ref()
            .and_then(|detail| detail.base.as_deref());
        assert_eq!(base, used.then_some(link.as_str()), "{length}");
    }
    Ok(())
}

#[test]
fn test_update_base_keeps_current_base_over_cap() {
    for (length, used) in [(MAX_BASE, true), (MAX_BASE + 1, false)] {
        let next = base_of(length);
        let expected = if used { next.as_str() } else { OUTER };

        let mut context = BaseUrlContext::with_base(OUTER);
        context.update_base(&next);
        assert_eq!(context.base(), Some(expected), "update_base {length}");

        let child = BaseUrlContext::with_base(OUTER).child_with_base(&next);
        assert_eq!(child.base(), Some(expected), "child_with_base {length}");
    }
}

// ── Authors ─────────────────────────────────────────────────────────────────

fn assert_inheritance(feed: &ParsedFeed, inherited: bool) {
    let entry: &Entry = &feed.entries[0];
    assert_eq!(!entry.authors.is_empty(), inherited, "authors");
    assert_eq!(entry.author.is_some(), inherited, "author");
    if !inherited {
        assert!(entry.author_detail.is_none(), "author_detail");
    }
    let own = &feed.entries[1];
    assert_eq!(own.authors.len(), 1, "own authors");
    assert_eq!(own.author.as_deref(), Some("Own"), "own author");
}

#[test]
fn test_json_feed_authors_cap() -> Result<()> {
    // name 1000 + url 1000 + avatar = total
    for (total, inherited) in [(MAX_AUTHORS, true), (MAX_AUTHORS + 1, false)] {
        let name = "n".repeat(1000);
        let url = "u".repeat(1000);
        let avatar = "a".repeat(total - 2000);
        let feed = parse_clean(&json(
            &format!(r#""authors":[{{"name":"{name}","url":"{url}","avatar":"{avatar}"}}],"#),
            r#"{"id":"1"},{"id":"2","authors":[{"name":"Own"}]}"#,
        ))?;
        assert_eq!(feed.feed.authors.len(), 1, "{total}");
        assert_eq!(feed.feed.authors[0].name.as_deref(), Some(name.as_str()));
        assert_inheritance(&feed, inherited);
    }
    Ok(())
}

const ATOM_ENTRIES: &str =
    "<entry><id>1</id></entry><entry><id>2</id><author><name>Own</name></author></entry>";

#[test]
fn test_atom_feed_authors_cap() -> Result<()> {
    // authors (name + uri) plus the `author` string (name) = total
    for (total, inherited) in [(MAX_AUTHORS, true), (MAX_AUTHORS + 1, false)] {
        let name = "n".repeat(1000);
        let uri = "u".repeat(total - 2000);
        let feed = parse_clean(&atom(
            "",
            &format!("<author><name>{name}</name><uri>{uri}</uri></author>{ATOM_ENTRIES}"),
        ))?;
        assert_eq!(feed.feed.author.as_deref(), Some(name.as_str()), "{total}");
        assert_eq!(feed.feed.authors.len(), 1, "{total}");
        assert_eq!(feed.feed.authors[0].uri.as_deref(), Some(uri.as_str()));
        assert_inheritance(&feed, inherited);
    }
    Ok(())
}

#[test]
fn test_atom_rejected_author_uri_counts_towards_authors_cap() -> Result<()> {
    for (length, inherited) in [(16, true), (3000, false)] {
        let uri = format!("data:{}", "a".repeat(length));
        let feed = parse_clean(&atom(
            "",
            &format!("<author><name>a</name><uri>{uri}</uri></author>{ATOM_ENTRIES}"),
        ))?;
        assert_eq!(
            feed.feed.authors[0].uri.as_deref(),
            Some(""),
            "uri {length}"
        );
        assert_inheritance(&feed, inherited);
    }
    Ok(())
}

#[test]
fn test_json_feed_rejected_author_avatar_counts_towards_authors_cap() -> Result<()> {
    for (length, inherited) in [(16, true), (3000, false)] {
        let avatar = format!("data:{}", "a".repeat(length));
        let feed = parse_clean(&json(
            &format!(r#""authors":[{{"name":"a","avatar":"{avatar}"}}],"#),
            r#"{"id":"1"},{"id":"2","authors":[{"name":"Own"}]}"#,
        ))?;
        assert_eq!(
            feed.feed.authors[0].avatar.as_deref(),
            Some(""),
            "avatar {length}"
        );
        assert_inheritance(&feed, inherited);
    }
    Ok(())
}

#[test]
fn test_atom_large_dc_creator_counts_towards_authors_cap() -> Result<()> {
    let creator = "c".repeat(3000);
    let data = atom(
        r#"xmlns:dc="http://purl.org/dc/elements/1.1/""#,
        &format!("<author><name>a</name></author><dc:creator>{creator}</dc:creator>{ATOM_ENTRIES}"),
    );
    let limits = feedparser_rs::ParserLimits::default().with_max_authors(1);
    let feed = feedparser_rs::parse_with_limits(data.as_bytes(), limits)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(feed.feed.authors.len(), 1);
    assert_eq!(feed.feed.author.as_deref(), Some(creator.as_str()));
    assert_inheritance(&feed, false);
    Ok(())
}

// ── skipDays ────────────────────────────────────────────────────────────────

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn skip_days(days: &str) -> Result<Vec<String>> {
    let data = rss("", &format!("<skipDays>{days}</skipDays>"));
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(feed.feed.skipdays)
}

#[test]
fn test_skip_days_stores_canonical_weekday_names() -> Result<()> {
    let days = "<day>monday</day><day> SUNDAY </day><day>Funday</day><day>Monday</day>";
    assert_eq!(skip_days(days)?, ["Monday", "Sunday"]);
    Ok(())
}

#[test]
fn test_skip_days_is_bounded_by_the_seven_weekdays() -> Result<()> {
    let mut days = String::new();
    for index in 0..60_000 {
        let _ = write!(days, "<day>{index}</day>");
    }
    for day in WEEKDAYS.iter().rev().chain(&WEEKDAYS) {
        let _ = write!(days, "<day>{day}</day>");
    }
    let expected: Vec<&str> = WEEKDAYS.iter().rev().copied().collect();
    assert_eq!(skip_days(&days)?, expected);
    Ok(())
}
