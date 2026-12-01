//! Acceptance tests for #557: Podcast 2.0 matched by namespace URI in RSS 2.0,
//! RSS 1.0 and Atom.

use feedparser_rs::{Entry, ParsedFeed, PodcastMeta, Result, parse};

const PODCAST: &str = "https://podcastindex.org/namespace/1.0";
const OTHER: &str = "http://other.example/ns";
const MALFORMED: &str = "Malformed XML attributes";

const FOLLOW: &str = r#"url="http://a.example/follow""#;
const CHAT: &str = r#"server="irc.example" protocol="irc""#;
const TRANSCRIPT: &str = r#"url="http://a.example/t.vtt" type="text/vtt""#;

fn rss20(xmlns: &str, channel: &str, item: &str) -> String {
    format!(r#"<rss version="2.0" {xmlns}><channel>{channel}<item>{item}</item></channel></rss>"#)
}

fn atom(xmlns: &str, feed: &str, entry: &str) -> String {
    format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom" {xmlns}>{feed}<entry>{entry}</entry></feed>"#
    )
}

fn rss10(xmlns: &str, channel: &str, item: &str) -> String {
    format!(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" {xmlns}>
<channel><title>T</title>{channel}</channel><item><title>a</title>{item}</item></rdf:RDF>"#
    )
}

fn bound(prefix: &str, uri: &str) -> String {
    format!(r#"xmlns:{prefix}="{uri}""#)
}

fn parse_clean(data: &str) -> Result<ParsedFeed> {
    let feed = parse(data.as_bytes())?;
    assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
    assert_eq!(feed.entries.len(), 1, "{data}");
    Ok(feed)
}

fn guid(meta: Option<&PodcastMeta>) -> Option<&str> {
    meta.and_then(|podcast| podcast.guid.as_deref())
}

fn feed_guid(feed: &ParsedFeed) -> Option<&str> {
    guid(feed.feed.podcast.as_deref())
}

fn season(entry: &Entry) -> Option<&str> {
    entry
        .podcast
        .as_ref()
        .and_then(|podcast| podcast.season.as_deref())
}

fn transcript_urls(entry: &Entry) -> Vec<&str> {
    entry
        .podcast_transcripts
        .iter()
        .map(|transcript| transcript.url.as_str())
        .collect()
}

fn person_names(entry: &Entry) -> Vec<&str> {
    entry
        .podcast_persons
        .iter()
        .map(|person| person.name.as_str())
        .collect()
}

/// Channel- and item-level elements under `prefix`, with the item values they yield.
fn assert_basic_podcast(data: &str) -> Result<()> {
    let feed = parse_clean(data)?;
    assert_eq!(feed_guid(&feed), Some("g"), "{data}");
    let entry = &feed.entries[0];
    assert_eq!(season(entry), Some("2"), "{data}");
    assert_eq!(person_names(entry), ["Ann"], "{data}");
    assert_eq!(transcript_urls(entry), ["http://a.example/t.vtt"], "{data}");
    Ok(())
}

fn basic_channel(prefix: &str) -> String {
    format!("<{prefix}:guid>g</{prefix}:guid>")
}

fn basic_item(prefix: &str) -> String {
    format!(
        "<{prefix}:season>2</{prefix}:season><{prefix}:person>Ann</{prefix}:person>\
<{prefix}:transcript {TRANSCRIPT}/>"
    )
}

#[test]
fn test_rss20_custom_prefix_is_recognized() -> Result<()> {
    assert_basic_podcast(&rss20(
        &bound("pc", PODCAST),
        &basic_channel("pc"),
        &basic_item("pc"),
    ))
}

#[test]
fn test_atom_podcast_elements_are_parsed() -> Result<()> {
    for prefix in ["podcast", "pc"] {
        assert_basic_podcast(&atom(
            &bound(prefix, PODCAST),
            &basic_channel(prefix),
            &basic_item(prefix),
        ))?;
    }
    Ok(())
}

#[test]
fn test_rss10_podcast_elements_are_parsed() -> Result<()> {
    for prefix in ["podcast", "pc"] {
        assert_basic_podcast(&rss10(
            &bound(prefix, PODCAST),
            &basic_channel(prefix),
            &basic_item(prefix),
        ))?;
    }
    Ok(())
}

#[test]
fn test_canonical_prefix_is_recognized_whatever_it_is_bound_to() -> Result<()> {
    for build in [atom, rss10] {
        assert_basic_podcast(&build(
            &bound("podcast", OTHER),
            &basic_channel("podcast"),
            &basic_item("podcast"),
        ))?;
    }
    Ok(())
}

fn assert_self_closing(data: &str) -> Result<()> {
    let feed = parse_clean(data)?;
    let meta = feed.feed.podcast.as_deref();
    assert_eq!(meta.map(|p| p.follow.len()), Some(1), "{data}");
    assert_eq!(meta.map(|p| p.chat.len()), Some(1), "{data}");
    let entry = &feed.entries[0];
    assert_eq!(transcript_urls(entry), ["http://a.example/t.vtt"], "{data}");
    Ok(())
}

#[test]
fn test_self_closing_podcast_elements_in_atom_and_rss10() -> Result<()> {
    let channel = format!("<pc:follow {FOLLOW}/><pc:chat {CHAT}/>");
    let item = format!("<pc:transcript {TRANSCRIPT}/>");
    for build in [atom, rss10] {
        assert_self_closing(&build(&bound("pc", PODCAST), &channel, &item))?;
    }
    Ok(())
}

#[test]
fn test_only_the_podcast_bound_prefix_is_read() -> Result<()> {
    let xmlns = format!("{} {}", bound("pc", PODCAST), bound("x", OTHER));
    let channel = "<x:guid>wrong</x:guid><pc:medium>podcast</pc:medium>";
    let item = format!("<x:person>Eve</x:person>{}", basic_item("pc"));
    for build in [rss20, atom, rss10] {
        let data = build(&xmlns, channel, &item);
        let feed = parse_clean(&data)?;
        let meta = feed.feed.podcast.as_deref();
        assert_eq!(
            meta.and_then(|p| p.medium.as_deref()),
            Some("podcast"),
            "{data}"
        );
        assert_eq!(guid(meta), None, "{data}");
        assert_eq!(person_names(&feed.entries[0]), ["Ann"], "{data}");
    }
    Ok(())
}

#[test]
fn test_element_names_match_exactly() -> Result<()> {
    let channel = "<podcast:guid>g</podcast:guid><podcast:guidance>wrong</podcast:guidance>";
    for build in [rss20, atom, rss10] {
        let data = build(&bound("podcast", PODCAST), channel, "");
        assert_eq!(feed_guid(&parse_clean(&data)?), Some("g"), "{data}");
    }
    Ok(())
}

#[test]
fn test_podroll_with_custom_prefix_ignores_foreign_same_named_child() -> Result<()> {
    let xmlns = format!("{} {}", bound("pc", PODCAST), bound("x", OTHER));
    let channel = r#"<pc:podroll><pc:remoteItem feedGuid="a"/><x:podroll></x:podroll>
<x:remoteItem feedGuid="foreign"/><pc:remoteItem feedGuid="b"/></pc:podroll><pc:guid>g</pc:guid>"#;
    for build in [rss20, atom, rss10] {
        let data = build(&xmlns, channel, "");
        let feed = parse_clean(&data)?;
        let meta = feed.feed.podcast.as_deref();
        let guids: Vec<_> = meta
            .into_iter()
            .flat_map(|p| &p.podroll)
            .filter_map(|item| item.feed_guid.as_deref())
            .collect();
        assert_eq!(guids, ["a", "b"], "{data}");
        assert_eq!(guid(meta), Some("g"), "{data}");
    }
    Ok(())
}

#[test]
fn test_nested_item_containers_with_custom_prefix() -> Result<()> {
    let item = r#"<pc:alternateEnclosure type="audio/mpeg">
<pc:source uri="http://a.example/1.mp3"/><pc:integrity type="sri" value="v">sha256-abc</pc:integrity>
</pc:alternateEnclosure>
<pc:value type="lightning" method="keysend">
<pc:valueRecipient name="host" type="node" address="abc" split="100"/>
<pc:valueTimeSplit startTime="1" duration="2"><pc:remoteItem feedGuid="r"/></pc:valueTimeSplit>
</pc:value>
<pc:season>2</pc:season>"#;
    for build in [rss20, atom, rss10] {
        let data = build(&bound("pc", PODCAST), "", item);
        let feed = parse_clean(&data)?;
        let podcast = feed.entries[0].podcast.as_deref();
        let enclosures = podcast.map(|p| p.alternate_enclosures.as_slice());
        assert_eq!(
            enclosures.map(|e| (e.len(), e.first().map(|first| first.sources.len()))),
            Some((1, Some(1))),
            "{data}"
        );
        let value = podcast.and_then(|p| p.value.as_ref());
        assert_eq!(
            value.map(|v| (v.recipients.len(), v.time_splits.len())),
            Some((1, 1)),
            "{data}"
        );
        assert_eq!(season(&feed.entries[0]), Some("2"), "{data}");
    }
    Ok(())
}

fn assert_malformed(data: &str) -> Result<()> {
    let feed = parse(data.as_bytes())?;
    assert!(feed.bozo, "{data}");
    assert_eq!(feed.bozo_exception.as_deref(), Some(MALFORMED), "{data}");
    Ok(())
}

#[test]
fn test_malformed_podcast_attributes_set_bozo_in_atom_and_rss10() -> Result<()> {
    let follow = r#"<podcast:follow url="http://a.example/f" url="http://a.example/g"/>"#;
    let transcript =
        r#"<podcast:transcript url="http://a.example/t" type="text/vtt" type="text/srt"/>"#;
    for build in [atom, rss10] {
        assert_malformed(&build(&bound("podcast", PODCAST), follow, ""))?;
        assert_malformed(&build(&bound("podcast", PODCAST), "", transcript))?;
    }
    Ok(())
}
