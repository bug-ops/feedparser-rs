//! Podcast 2.0 elements must leave the reader exactly after themselves, so that
//! following siblings and entries survive.

use feedparser_rs::{ParsedFeed, PodcastEntryMeta, Result, parse};

const PODCAST: &str = r#"xmlns:podcast="https://podcastindex.org/namespace/1.0""#;

type Build = fn(&str, &str) -> String;

fn rss20(channel: &str, item: &str) -> String {
    format!(
        r#"<rss version="2.0" {PODCAST}><channel>{channel}<title>T</title>
<item>{item}<title>a</title></item><item><title>b</title></item></channel></rss>"#
    )
}

fn atom(channel: &str, item: &str) -> String {
    format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" {PODCAST}>{channel}<title>T</title>
<entry>{item}<title>a</title></entry><entry><title>b</title></entry></feed>"#
    )
}

fn rss10(channel: &str, item: &str) -> String {
    format!(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" {PODCAST}>
<channel>{channel}<title>T</title></channel><item>{item}<title>a</title></item><item><title>b</title></item></rdf:RDF>"#
    )
}

const FORMATS: [Build; 3] = [rss20, atom, rss10];

/// Asserts that nothing around the payload was consumed or misread.
fn parse_intact(data: &str) -> Result<ParsedFeed> {
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
    assert_eq!(feed.feed.title.as_deref(), Some("T"), "{data}");
    assert_eq!(feed.feed.subtitle, None, "{data}");
    let titles: Vec<_> = feed.entries.iter().map(|e| e.title.as_deref()).collect();
    assert_eq!(titles, [Some("a"), Some("b")], "{data}");
    assert_eq!(feed.entries[0].summary, None, "{data}");
    Ok(feed)
}

fn podcast(feed: &ParsedFeed) -> Option<&PodcastEntryMeta> {
    feed.entries.first().and_then(|e| e.podcast.as_deref())
}

fn enclosure_parts(data: &str) -> Result<(Option<String>, usize)> {
    let feed = parse_intact(data)?;
    let enclosure = podcast(&feed).and_then(|p| p.alternate_enclosures.first());
    Ok((
        enclosure
            .and_then(|e| e.integrity.as_ref())
            .map(|i| format!("{}:{}", i.type_, i.value)),
        enclosure.map_or(0, |e| e.sources.len()),
    ))
}

#[test]
fn test_integrity_keeps_following_siblings_and_entries() -> Result<()> {
    for integrity in [
        r#"<podcast:integrity type="sri" value="sha384-x"/>"#,
        r#"<podcast:integrity type="sri" value="sha384-x"></podcast:integrity>"#,
        r#"<podcast:integrity type="sri">sha384-x</podcast:integrity>"#,
        r#"<podcast:integrity type="sri" value="attr">sha384-x</podcast:integrity>"#,
    ] {
        let item = format!(
            r#"<podcast:alternateEnclosure type="audio/mpeg">{integrity}
<podcast:source uri="http://a.example/1.mp3"/></podcast:alternateEnclosure>"#
        );
        for build in FORMATS {
            let data = build("", &item);
            assert_eq!(
                enclosure_parts(&data)?,
                (Some("sri:sha384-x".to_string()), 1),
                "{data}"
            );
        }
    }
    Ok(())
}

#[test]
fn test_incomplete_integrity_is_dropped() -> Result<()> {
    for integrity in [
        r#"<podcast:integrity type="sri"/>"#,
        r#"<podcast:integrity value="sha384-x"/>"#,
    ] {
        let item = format!(
            r#"<podcast:alternateEnclosure type="audio/mpeg">{integrity}</podcast:alternateEnclosure>"#
        );
        let data = rss20("", &item);
        assert_eq!(enclosure_parts(&data)?, (None, 0), "{data}");
    }
    Ok(())
}

#[test]
fn test_source_forms_keep_following_siblings() -> Result<()> {
    let item = r#"<podcast:alternateEnclosure type="audio/mpeg">
<podcast:source uri="http://a.example/1.mp3"></podcast:source>
<podcast:source uri="http://a.example/2.mp3"/></podcast:alternateEnclosure>"#;
    for build in FORMATS {
        let data = build("", item);
        assert_eq!(enclosure_parts(&data)?, (None, 2), "{data}");
    }
    Ok(())
}

#[test]
fn test_self_closing_podroll_children() -> Result<()> {
    let channel = r#"<podcast:podroll><podcast:unknown/><podcast:remoteItem feedGuid="a"/>
<podcast:remoteItem feedGuid="b"/></podcast:podroll>"#;
    for build in FORMATS {
        let data = build(channel, "");
        let feed = parse_intact(&data)?;
        let items = feed.feed.podcast.as_deref().map(|p| p.podroll.len());
        assert_eq!(items, Some(2), "{data}");
    }
    Ok(())
}

#[test]
fn test_self_closing_value_children() -> Result<()> {
    let item = r#"<podcast:value type="lightning" method="keysend"><podcast:unknown/>
<podcast:valueTimeSplit startTime="9" duration="9"/>
<podcast:valueTimeSplit startTime="1" duration="2"><podcast:unknown/>
<podcast:valueRecipient name="r" type="node" address="x" split="1"/>
<podcast:remoteItem feedGuid="first"/><podcast:remoteItem feedGuid="second"/>
</podcast:valueTimeSplit>
<podcast:valueRecipient name="host" type="node" address="abc" split="100"/></podcast:value>"#;
    for build in FORMATS {
        let data = build("", item);
        let feed = parse_intact(&data)?;
        let value = podcast(&feed).and_then(|p| p.value.as_ref());
        assert_eq!(value.map(|v| v.recipients.len()), Some(1), "{data}");
        let splits = value.map_or_default(|v| v.time_splits.as_slice());
        assert_eq!(splits.len(), 1, "{data}");
        assert_eq!(splits[0].recipients.len(), 1, "{data}");
        let remote = splits[0].remote_item.as_ref();
        assert_eq!(
            remote.and_then(|r| r.feed_guid.as_deref()),
            Some("first"),
            "{data}"
        );
    }
    Ok(())
}

/// Elements that carry no readable value: each must still be consumed exactly.
#[test]
fn test_ignored_elements_keep_following_siblings() -> Result<()> {
    const CHILDREN: &str =
        "<summary>no</summary><subtitle>no</subtitle><description>no</description>";
    let mut items = vec![
        "<podcast:person/>".to_string(),
        "<podcast:unknown/>".to_string(),
        "<podcast:soundbite/>".to_string(),
        "<podcast:socialInteract/>".to_string(),
        r#"<podcast:socialInteract uri="http://a.example/p"/>"#.to_string(),
    ];
    items.extend([
        format!("<podcast:unknown>{CHILDREN}</podcast:unknown>"),
        format!("<podcast:soundbite>{CHILDREN}</podcast:soundbite>"),
        format!("<podcast:socialInteract>{CHILDREN}</podcast:socialInteract>"),
        format!(
            r#"<podcast:socialInteract uri="http://a.example/p">{CHILDREN}</podcast:socialInteract>"#
        ),
    ]);
    for build in FORMATS {
        for item in &items {
            parse_intact(&build("", item))?;
        }
        parse_intact(&build("<podcast:unknown/>", ""))?;
        parse_intact(&build(
            &format!("<podcast:unknown>{CHILDREN}</podcast:unknown>"),
            "",
        ))?;
    }
    Ok(())
}
