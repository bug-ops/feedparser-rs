//! Property tests: the parser and date parser never panic, and parser limits hold (#576).

use feedparser_rs::util::date::parse_date;
use feedparser_rs::{
    Entry, ParseOptions, ParsedFeed, ParserLimits, TextConstruct, parse_with_options,
};
use jiff::Timestamp;
use jiff::fmt::rfc2822;
use jiff::tz::{Offset, TimeZone};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

const CAP: usize = 2;
const TEXT_CAP: usize = 16;

const RSS: &str = r#"<?xml version="1.0"?><rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:media="http://search.yahoo.com/mrss/"><channel><title>A channel title longer than the cap</title><link>http://example.com/</link><link>http://example.com/2</link><link>http://example.com/3</link><description>&lt;p&gt;Feed &amp;amp; description&lt;/p&gt;</description><category>a</category><category>b</category><category>c</category><item><title>Item title longer than the cap</title><link>http://example.com/a?x=1&amp;y=2</link><description><![CDATA[<b>bold</b> summary text]]></description><author>a@example.com</author><dc:creator>B</dc:creator><dc:creator>C</dc:creator><category>a</category><category>b</category><category>c</category><enclosure url="http://example.com/1.mp3" length="1" type="audio/mpeg"/><enclosure url="http://example.com/2.mp3" length="1" type="audio/mpeg"/><enclosure url="http://example.com/3.mp3" length="1" type="audio/mpeg"/><media:title>media title</media:title></item><item><title>Two</title><description><p>One.</p><p>Two.</p></description></item><item><title>Three</title></item></channel></rss>"#;

const ATOM: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title type="html">&lt;i&gt;Atom feed title&lt;/i&gt;</title><link href="http://example.com/"/><link rel="self" href="http://example.com/self"/><link rel="related" href="http://example.com/r"/><subtitle>subtitle longer than the cap</subtitle><author><name>A</name></author><author><name>B</name></author><author><name>C</name></author><category term="a"/><category term="b"/><category term="c"/><entry><title type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml">An <b>xhtml</b> entry title</div></title><link href="http://example.com/1"/><link rel="enclosure" href="http://example.com/1.mp3"/><link rel="enclosure" href="http://example.com/2.mp3"/><link rel="enclosure" href="http://example.com/3.mp3"/><summary>summary longer than the cap</summary><content type="html">&lt;p&gt;content&lt;/p&gt;</content></entry><entry><title>Two</title></entry><entry><title>Three</title></entry></feed>"#;

const JSON: &str = r#"{"version":"https://jsonfeed.org/version/1.1","title":"A JSON feed title longer than the cap","description":"description longer than the cap","home_page_url":"http://example.com/","feed_url":"http://example.com/feed.json","authors":[{"name":"A"},{"name":"B"},{"name":"C"}],"items":[{"id":1,"title":"Item title longer than the cap","summary":"summary longer than the cap","url":"http://example.com/1","external_url":"http://example.com/x","tags":["a","b","c"],"attachments":[{"url":"u1","mime_type":"a/b"},{"url":"u2","mime_type":"a/b"},{"url":"u3","mime_type":"a/b"}]},{"id":"2"},{"id":"3"}]}"#;

fn config() -> ProptestConfig {
    ProptestConfig {
        cases: 256,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "proptest-regressions/test_576_properties.txt",
        ))),
        ..ProptestConfig::default()
    }
}

fn options() -> ParseOptions {
    let limits = ParserLimits::default()
        .with_max_entries(CAP)
        .with_max_links_per_feed(CAP)
        .with_max_links_per_entry(CAP)
        .with_max_tags(CAP)
        .with_max_authors(CAP)
        .with_max_enclosures(CAP)
        .with_max_text_length(TEXT_CAP);
    ParseOptions::default()
        .with_sanitize_html(false)
        .with_limits(limits)
}

fn document() -> impl Strategy<Value = &'static [u8]> {
    prop_oneof![
        Just(RSS.as_bytes()),
        Just(ATOM.as_bytes()),
        Just(JSON.as_bytes()),
    ]
}

fn truncated() -> impl Strategy<Value = Vec<u8>> {
    (document(), any::<prop::sample::Index>())
        .prop_map(|(doc, cut)| doc.iter().copied().take(cut.index(doc.len())).collect())
}

/// Replaces a short range with random bytes or a copy of another range of the same document.
fn spliced() -> impl Strategy<Value = Vec<u8>> {
    let insert = prop_oneof![
        prop::collection::vec(any::<u8>(), 0..16).prop_map(Ok),
        (any::<prop::sample::Index>(), 0..64_usize).prop_map(Err),
    ];
    (
        document(),
        any::<prop::sample::Index>(),
        0..64_usize,
        insert,
    )
        .prop_map(|(doc, at, removed, insert)| {
            let at = at.index(doc.len());
            let insert = insert.unwrap_or_else(|(from, len)| {
                doc.iter()
                    .copied()
                    .skip(from.index(doc.len()))
                    .take(len)
                    .collect()
            });
            let mut out: Vec<u8> = doc.iter().copied().take(at).collect();
            out.extend(insert);
            out.extend(doc.iter().skip(at + removed));
            out
        })
}

fn check_text(text: Option<&str>, detail: Option<&TextConstruct>) -> Result<(), TestCaseError> {
    for value in text.into_iter().chain(detail.map(|d| d.value.as_str())) {
        prop_assert!(value.len() <= TEXT_CAP, "{} bytes: {value:?}", value.len());
    }
    Ok(())
}

fn check_entry(entry: &Entry) -> Result<(), TestCaseError> {
    prop_assert!(entry.links.len() <= CAP);
    prop_assert!(entry.tags.len() <= CAP);
    prop_assert!(entry.authors.len() <= CAP);
    prop_assert!(entry.enclosures.len() <= CAP);
    check_text(entry.title.as_deref(), entry.title_detail.as_ref())?;
    check_text(entry.summary.as_deref(), entry.summary_detail.as_ref())
}

fn check_caps(parsed: &ParsedFeed) -> Result<(), TestCaseError> {
    let feed = &parsed.feed;
    prop_assert!(parsed.entries.len() <= CAP);
    prop_assert!(feed.links.len() <= CAP);
    prop_assert!(feed.tags.len() <= CAP);
    prop_assert!(feed.authors.len() <= CAP);
    check_text(feed.title.as_deref(), feed.title_detail.as_ref())?;
    check_text(feed.summary.as_deref(), feed.summary_detail.as_ref())?;
    parsed.entries.iter().try_for_each(check_entry)
}

fn parse_and_check(data: &[u8]) -> Result<(), TestCaseError> {
    parse_with_options(data, &options()).map_or(Ok(()), |parsed| check_caps(&parsed))
}

/// A whole-second instant from 1970 to 2099 and a whole-minute UTC offset.
fn instant() -> impl Strategy<Value = (Timestamp, Offset)> {
    (0..4_102_444_800_i64, -12 * 60..=14 * 60_i32).prop_filter_map(
        "in jiff range",
        |(second, minutes)| {
            let timestamp = Timestamp::from_second(second).ok()?;
            let offset = Offset::from_seconds(minutes * 60).ok()?;
            Some((timestamp, offset))
        },
    )
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn parse_date_accepts_any_string(input in any::<String>()) {
        let _parsed = parse_date(&input);
    }

    #[test]
    fn rfc3339_round_trips((timestamp, offset) in instant()) {
        let input = timestamp.display_with_offset(offset).to_string();
        prop_assert_eq!(parse_date(&input), Some(timestamp), "{}", input);
    }

    #[test]
    fn rfc2822_round_trips((timestamp, offset) in instant()) {
        let input = rfc2822::to_string(&timestamp.to_zoned_datetime(TimeZone::fixed(offset)));
        prop_assert!(input.is_ok());
        let input = input.unwrap_or_default();
        prop_assert_eq!(parse_date(&input), Some(timestamp), "{}", input);
    }

    #[test]
    fn arbitrary_bytes_respect_limits(data in prop::collection::vec(any::<u8>(), 0..2048)) {
        parse_and_check(&data)?;
    }

    #[test]
    fn truncated_documents_respect_limits(data in truncated()) {
        parse_and_check(&data)?;
    }

    #[test]
    fn spliced_documents_respect_limits(data in spliced()) {
        parse_and_check(&data)?;
    }
}

#[test]
fn fixtures_are_well_formed_and_reach_the_caps() {
    for document in [RSS, ATOM, JSON] {
        let parsed = parse_with_options(document.as_bytes(), &options());
        assert!(
            parsed.is_ok_and(|feed| feed.entries.len() == CAP),
            "{document}"
        );
    }
}
