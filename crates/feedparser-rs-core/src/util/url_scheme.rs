//! URI scheme allow-list for URL-valued output fields (#683).
//!
//! A feed is untrusted input, so a `javascript:` or `data:` value must not reach a consumer
//! that renders it as a link. Every link-valued field is a [`Url`], whose constructors enforce
//! the allow-list. [`scrub_feed_urls`] runs on parse results and takes every result struct
//! apart without `..`, nested ones with no link-valued field included, so a new field has to
//! be classified to compile: a link-valued one has to be a `Url`. A field that holds a result
//! struct is bound by name, never `_`. `scheme` and `srs_name` are identifiers, not links.

use crate::namespace::georss::GeoLocation;
use crate::namespace::syndication::SyndicationMeta;
use crate::types::{
    Cloud, Content, Enclosure, Entry, FeedMeta, Generator, Image, InReplyTo, ItunesCategory,
    ItunesEntryMeta, ItunesFeedMeta, ItunesOwner, Link, MediaContent, MediaCopyright, MediaCredit,
    MediaRating, MediaThumbnail, ParsedFeed, Person, PodcastAlternateEnclosure,
    PodcastAlternateEnclosureSource, PodcastChapters, PodcastChat, PodcastEntryMeta, PodcastFollow,
    PodcastFunding, PodcastIntegrity, PodcastLocation, PodcastMeta, PodcastPerson,
    PodcastRemoteItem, PodcastSocialInteract, PodcastSoundbite, PodcastTranscript, PodcastTxt,
    PodcastUpdateFrequency, PodcastValue, PodcastValueRecipient, PodcastValueTimeSplit, Source,
    Tag, TextConstruct, TextInput, Url,
};

/// Python feedparser's `ACCEPTABLE_URI_SCHEMES`, plus `tel`.
const ACCEPTABLE_SCHEMES: &[&str] = &[
    "aim", "callto", "cvs", "facetime", "feed", "file", "ftp", "git", "gopher", "gtalk", "h323",
    "hdl", "http", "https", "imap", "irc", "irc6", "ircs", "itms", "magnet", "mailto", "mms",
    "msnim", "news", "nntp", "prospero", "rsync", "rtsp", "rtspu", "sftp", "shttp", "sip", "sips",
    "skype", "smb", "snews", "ssh", "svn", "svn+ssh", "tel", "telnet", "wais", "ymsg",
];

/// Verdict on the scheme of a URL-valued string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemeClass {
    /// No scheme.
    Relative,
    /// A scheme on the allow-list.
    Acceptable,
    /// Any other scheme.
    Unacceptable,
}

/// Reads the scheme the way a browser does: surrounding controls and spaces are ignored,
/// as are tabs and line breaks anywhere.
pub fn classify(url: &str) -> SchemeClass {
    let mut chars = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'));
    // Longer than any accepted scheme: an overlong one is unacceptable either way.
    let mut scheme = [0u8; 16];
    let mut len = 0;
    for c in chars.by_ref() {
        match c {
            ':' if len > 0 => {
                let accepted = scheme
                    .get(..len)
                    .is_some_and(|s| ACCEPTABLE_SCHEMES.iter().any(|a| a.as_bytes() == s));
                return if accepted {
                    SchemeClass::Acceptable
                } else {
                    SchemeClass::Unacceptable
                };
            }
            c if c.is_ascii_alphabetic()
                || (len > 0 && (c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))) =>
            {
                if let Some(slot) = scheme.get_mut(len) {
                    *slot = c.to_ascii_lowercase() as u8;
                }
                len += 1;
            }
            _ => return SchemeClass::Relative,
        }
    }
    SchemeClass::Relative
}

/// Whether `url` has nothing to follow: empty, or only spaces and controls.
pub fn is_blank(url: &str) -> bool {
    url.chars().all(|c| c <= ' ' || c.is_whitespace())
}

/// Whether `url` has a scheme that is not on the allow-list, so it must not be kept.
pub fn is_unacceptable(url: &str) -> bool {
    classify(url) == SchemeClass::Unacceptable
}

fn url(value: &mut Url) {
    if is_unacceptable(value) {
        *value = Url::default();
    }
}

fn optional_url(value: &mut Option<Url>) {
    if let Some(value) = value {
        url(value);
    }
}

fn each<T>(values: &mut [T], scrub: fn(&mut T)) {
    values.iter_mut().for_each(scrub);
}

fn optionally<T>(value: Option<&mut T>, scrub: fn(&mut T)) {
    if let Some(value) = value {
        scrub(value);
    }
}

/// Takes `feed` apart and blanks any URL-valued field whose scheme is not acceptable, which
/// a [`Url`] never holds.
///
/// `ParsedFeed::href`, identifiers, namespaces and JSON extensions are left as they are.
pub fn scrub_feed_urls(parsed: &mut ParsedFeed) {
    let ParsedFeed {
        feed,
        entries,
        bozo: _,
        bozo_exception: _,
        encoding: _,
        version: _,
        namespaces: _,
        status: _,
        href: _,
        etag: _,
        modified: _,
        #[cfg(feature = "http")]
            headers: _,
    } = parsed;
    feed_meta(feed);
    each(entries, entry);
}

fn feed_meta(meta: &mut FeedMeta) {
    let FeedMeta {
        title: _,
        title_detail,
        link,
        links,
        subtitle: _,
        subtitle_detail,
        summary: _,
        summary_detail,
        updated: _,
        updated_str: _,
        published: _,
        published_str: _,
        author: _,
        author_detail,
        authors,
        contributors,
        publisher: _,
        publisher_detail,
        language: _,
        rights: _,
        rights_detail,
        generator: _,
        generator_detail,
        image: feed_image,
        icon,
        logo,
        tags,
        id: _,
        ttl: _,
        docs,
        itunes,
        podcast,
        dc_creator: _,
        dc_publisher: _,
        dc_rights: _,
        license,
        syndication,
        r#where,
        geo_lat: _,
        geo_long: _,
        next_url,
        media_thumbnail,
        media_content,
        media_rating,
        media_keywords: _,
        cloud:
            None
            | Some(Cloud {
                domain: _,
                port: _,
                path: _,
                register_procedure: _,
                protocol: _,
            }),
        textinput,
        skiphours: _,
        skipdays: _,
        json_extensions: _,
        bases: _,
    } = meta;
    for detail in [title_detail, subtitle_detail, summary_detail, rights_detail] {
        optionally(detail.as_mut(), text_construct);
    }
    for value in [link, icon, logo, docs, license, next_url] {
        optional_url(value);
    }
    each(links, scrub_link);
    optionally(author_detail.as_mut(), person);
    optionally(publisher_detail.as_mut(), person);
    each(authors, person);
    each(contributors, person);
    optionally(generator_detail.as_mut(), generator);
    optionally(feed_image.as_mut(), image);
    optionally(itunes.as_deref_mut(), itunes_feed);
    optionally(podcast.as_deref_mut(), podcast_meta);
    each(media_thumbnail, thumbnail);
    each(media_content, media);
    optionally(textinput.as_mut(), text_input);
    tags.iter().for_each(inert_tag);
    syndication
        .as_deref()
        .into_iter()
        .for_each(inert_syndication);
    r#where.as_deref().into_iter().for_each(inert_geo);
    media_rating.iter().for_each(inert_rating);
}

fn entry(entry: &mut Entry) {
    let Entry {
        id: _,
        title: _,
        title_detail,
        link,
        links,
        subtitle: _,
        subtitle_detail,
        rights: _,
        rights_detail,
        summary: _,
        summary_detail,
        content,
        published: _,
        published_str: _,
        updated: _,
        updated_str: _,
        created: _,
        created_str: _,
        expired: _,
        author: _,
        author_detail,
        authors,
        contributors,
        publisher: _,
        publisher_detail,
        tags,
        enclosures,
        comments,
        source,
        image: entry_image,
        itunes,
        dc_creator: _,
        dc_date: _,
        dc_subject: _,
        dc_rights: _,
        media_thumbnail,
        media_content,
        media_credit,
        media_copyright,
        media_rating,
        media_keywords: _,
        media_description: _,
        media_title: _,
        podcast_transcripts,
        podcast_persons,
        podcast,
        r#where,
        geo_lat: _,
        geo_long: _,
        license,
        in_reply_to,
        thr_total: _,
        slash_comments: _,
        slash_hit_parade: _,
        wfw_comment_rss,
        guidislink: _,
        language: _,
        external_url,
        json_extensions: _,
        bases: _,
    } = entry;
    for detail in [title_detail, subtitle_detail, summary_detail, rights_detail] {
        optionally(detail.as_mut(), text_construct);
    }
    for value in [link, comments, license, wfw_comment_rss, external_url] {
        optional_url(value);
    }
    each(links, scrub_link);
    each(content, scrub_content);
    optionally(author_detail.as_mut(), person);
    optionally(publisher_detail.as_mut(), person);
    each(authors, person);
    each(contributors, person);
    each(enclosures, enclosure);
    optionally(source.as_mut(), scrub_source);
    optionally(entry_image.as_mut(), image);
    optionally(itunes.as_deref_mut(), itunes_entry);
    each(media_thumbnail, thumbnail);
    each(media_content, media);
    optionally(media_copyright.as_mut(), copyright);
    each(podcast_transcripts, transcript);
    each(podcast_persons, podcast_person);
    optionally(podcast.as_deref_mut(), podcast_entry);
    each(in_reply_to, reply);
    tags.iter().for_each(inert_tag);
    media_credit.iter().for_each(inert_credit);
    media_rating.iter().for_each(inert_rating);
    r#where.as_deref().into_iter().for_each(inert_geo);
}

fn text_construct(construct: &mut TextConstruct) {
    let TextConstruct {
        value: _,
        content_type: _,
        language: _,
        base,
        origin: _,
    } = construct;
    optional_url(base);
}

fn scrub_content(content: &mut Content) {
    let Content {
        value: _,
        content_type: _,
        language: _,
        base,
        src,
    } = content;
    optional_url(base);
    optional_url(src);
}

fn scrub_link(link: &mut Link) {
    let Link {
        href,
        rel: _,
        link_type: _,
        title: _,
        length: _,
        hreflang: _,
        thr_count: _,
        thr_updated: _,
        json_extensions: _,
    } = link;
    url(href);
}

fn person(person: &mut Person) {
    let Person {
        name: _,
        email: _,
        uri,
        avatar,
        json_extensions: _,
    } = person;
    optional_url(uri);
    optional_url(avatar);
}

fn generator(generator: &mut Generator) {
    let Generator {
        name: _,
        href,
        version: _,
    } = generator;
    optional_url(href);
}

fn image(image: &mut Image) {
    let Image {
        url: source,
        title: _,
        link,
        width: _,
        height: _,
        description: _,
    } = image;
    url(source);
    optional_url(link);
}

fn text_input(input: &mut TextInput) {
    let TextInput {
        title: _,
        description: _,
        name: _,
        link,
    } = input;
    optional_url(link);
}

fn enclosure(enclosure: &mut Enclosure) {
    let Enclosure {
        url: source,
        length: _,
        enclosure_type: _,
        title: _,
        duration: _,
        json_extensions: _,
    } = enclosure;
    url(source);
}

fn scrub_source(source: &mut Source) {
    let Source {
        title: _,
        href,
        link,
        author: _,
        id: _,
        links,
        updated: _,
        updated_str: _,
        rights: _,
        guidislink: _,
        base,
    } = source;
    optional_url(href);
    optional_url(link);
    optional_url(base);
    each(links, scrub_link);
}

fn thumbnail(thumbnail: &mut MediaThumbnail) {
    let MediaThumbnail {
        url: source,
        width: _,
        height: _,
        time: _,
    } = thumbnail;
    url(source);
}

fn media(media: &mut MediaContent) {
    let MediaContent {
        url: source,
        content_type: _,
        medium: _,
        filesize: _,
        width: _,
        height: _,
        duration: _,
        bitrate: _,
        lang: _,
        channels: _,
        codec: _,
        expression: _,
        isdefault: _,
        samplingrate: _,
        framerate: _,
    } = media;
    url(source);
}

fn copyright(copyright: &mut MediaCopyright) {
    let MediaCopyright { url } = copyright;
    optional_url(url);
}

fn reply(reply: &mut InReplyTo) {
    let InReplyTo {
        ref_: _,
        href,
        type_: _,
        source,
    } = reply;
    optional_url(href);
    optional_url(source);
}

fn itunes_feed(itunes: &mut ItunesFeedMeta) {
    let ItunesFeedMeta {
        author: _,
        owner,
        categories,
        explicit: _,
        image,
        keywords: _,
        podcast_type: _,
        complete: _,
        new_feed_url,
        subtitle: _,
        summary: _,
        block: _,
    } = itunes;
    optional_url(image);
    optional_url(new_feed_url);
    owner.iter().for_each(inert_owner);
    categories.iter().for_each(inert_category);
}

fn itunes_entry(itunes: &mut ItunesEntryMeta) {
    let ItunesEntryMeta {
        title: _,
        author: _,
        duration: _,
        explicit: _,
        image,
        episode: _,
        season: _,
        episode_type: _,
        subtitle: _,
        summary: _,
    } = itunes;
    optional_url(image);
}

fn podcast_meta(podcast: &mut PodcastMeta) {
    let PodcastMeta {
        transcripts,
        funding,
        persons,
        guid: _,
        value,
        medium: _,
        locked: _,
        locked_owner: _,
        location:
            None
            | Some(PodcastLocation {
                name: _,
                geo: _,
                osm: _,
            }),
        podroll,
        txt,
        update_frequency,
        follow,
        chat,
        podping_uses_podping: _,
    } = podcast;
    each(transcripts, transcript);
    each(funding, scrub_funding);
    each(persons, podcast_person);
    optionally(value.as_mut(), podcast_value);
    each(podroll, remote_item);
    each(follow, scrub_follow);
    chat.iter().for_each(inert_chat);
    txt.iter().for_each(inert_txt);
    update_frequency.iter().for_each(inert_frequency);
}

// `inert_*`: types with no link-valued field, taken apart so that a new field has to be classified.
const fn inert_chat(chat: &PodcastChat) {
    let PodcastChat {
        server: _,
        protocol: _,
        account_id: _,
        space: _,
    } = chat;
}

const fn inert_tag(tag: &Tag) {
    let Tag {
        term: _,
        scheme: _,
        label: _,
    } = tag;
}

const fn inert_credit(credit: &MediaCredit) {
    let MediaCredit {
        role: _,
        scheme: _,
        content: _,
    } = credit;
}

const fn inert_rating(rating: &MediaRating) {
    let MediaRating {
        scheme: _,
        content: _,
    } = rating;
}

const fn inert_syndication(syndication: &SyndicationMeta) {
    let SyndicationMeta {
        update_period: _,
        update_frequency: _,
        update_base: _,
    } = syndication;
}

const fn inert_geo(geo: &GeoLocation) {
    let GeoLocation {
        geo_type: _,
        coordinates: _,
        srs_name: _,
        elev: _,
        feature_type_tag: _,
        feature_name: _,
        relationship_tag: _,
    } = geo;
}

const fn inert_owner(owner: &ItunesOwner) {
    let ItunesOwner { name: _, email: _ } = owner;
}

const fn inert_category(category: &ItunesCategory) {
    let ItunesCategory {
        text: _,
        subcategory: _,
    } = category;
}

const fn inert_recipient(recipient: &PodcastValueRecipient) {
    let PodcastValueRecipient {
        name: _,
        type_: _,
        address: _,
        split: _,
        fee: _,
    } = recipient;
}

const fn inert_soundbite(soundbite: &PodcastSoundbite) {
    let PodcastSoundbite {
        start_time: _,
        duration: _,
        title: _,
    } = soundbite;
}

const fn inert_txt(txt: &PodcastTxt) {
    let PodcastTxt {
        purpose: _,
        value: _,
    } = txt;
}

const fn inert_frequency(frequency: &PodcastUpdateFrequency) {
    let PodcastUpdateFrequency {
        rrule: _,
        complete: _,
        dtstart: _,
        label: _,
    } = frequency;
}

const fn inert_integrity(integrity: &PodcastIntegrity) {
    let PodcastIntegrity { type_: _, value: _ } = integrity;
}

fn podcast_entry(podcast: &mut PodcastEntryMeta) {
    let PodcastEntryMeta {
        transcript: transcripts,
        chapters,
        soundbite,
        persons,
        medium: _,
        season: _,
        episode: _,
        alternate_enclosures,
        value,
        location:
            None
            | Some(PodcastLocation {
                name: _,
                geo: _,
                osm: _,
            }),
        social_interact,
        txt,
        follow,
        chat,
    } = podcast;
    each(transcripts, transcript);
    optionally(chapters.as_mut(), scrub_chapters);
    each(persons, podcast_person);
    each(alternate_enclosures, alternate_enclosure);
    optionally(value.as_mut(), podcast_value);
    each(social_interact, social);
    each(follow, scrub_follow);
    chat.iter().for_each(inert_chat);
    soundbite.iter().for_each(inert_soundbite);
    txt.iter().for_each(inert_txt);
}

fn transcript(transcript: &mut PodcastTranscript) {
    let PodcastTranscript {
        url: source,
        transcript_type: _,
        language: _,
        rel: _,
    } = transcript;
    url(source);
}

fn scrub_funding(funding: &mut PodcastFunding) {
    let PodcastFunding {
        url: source,
        message: _,
    } = funding;
    url(source);
}

fn podcast_person(person: &mut PodcastPerson) {
    let PodcastPerson {
        name: _,
        role: _,
        group: _,
        img,
        href,
    } = person;
    optional_url(img);
    optional_url(href);
}

fn scrub_chapters(chapters: &mut PodcastChapters) {
    let PodcastChapters {
        url: source,
        type_: _,
    } = chapters;
    url(source);
}

fn alternate_enclosure(enclosure: &mut PodcastAlternateEnclosure) {
    let PodcastAlternateEnclosure {
        type_: _,
        length: _,
        bitrate: _,
        height: _,
        lang: _,
        title: _,
        rel: _,
        codecs: _,
        default: _,
        sources,
        integrity,
    } = enclosure;
    each(sources, enclosure_source);
    integrity.iter().for_each(inert_integrity);
}

fn enclosure_source(source: &mut PodcastAlternateEnclosureSource) {
    let PodcastAlternateEnclosureSource {
        uri,
        content_type: _,
    } = source;
    url(uri);
}

fn podcast_value(value: &mut PodcastValue) {
    let PodcastValue {
        type_: _,
        method: _,
        suggested: _,
        recipients,
        time_splits,
    } = value;
    each(time_splits, time_split);
    recipients.iter().for_each(inert_recipient);
}

fn time_split(split: &mut PodcastValueTimeSplit) {
    let PodcastValueTimeSplit {
        start_time: _,
        duration: _,
        remote_start_time: _,
        remote_percentage: _,
        recipients,
        remote_item: item,
    } = split;
    optionally(item.as_mut(), remote_item);
    recipients.iter().for_each(inert_recipient);
}

fn remote_item(item: &mut PodcastRemoteItem) {
    let PodcastRemoteItem {
        feed_guid: _,
        feed_url,
        item_guid: _,
        medium: _,
        title: _,
    } = item;
    optional_url(feed_url);
}

fn social(interact: &mut PodcastSocialInteract) {
    let PodcastSocialInteract {
        uri,
        protocol: _,
        account_id: _,
        account_url,
        priority: _,
    } = interact;
    url(uri);
    optional_url(account_url);
}

fn scrub_follow(follow: &mut PodcastFollow) {
    let PodcastFollow {
        url: source,
        platform: _,
    } = follow;
    url(source);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_reads_the_scheme_as_a_browser_does() {
        for value in [
            "javascript:x",
            " \u{1}JaVa\tScr\nipt:x",
            "data:text/html,x",
            "vbscript:x",
            "C:\\x",
            "averyveryverylongscheme:x",
        ] {
            assert_eq!(classify(value), SchemeClass::Unacceptable, "{value:?}");
        }
        for value in ["http://a", "HTTPS://a", "tel:+1", "svn+ssh://a", "feed:x"] {
            assert_eq!(classify(value), SchemeClass::Acceptable, "{value}");
        }
        for value in [
            "",
            "/a:b",
            "a/b:c",
            "#x:y",
            ":x",
            "1:2",
            "page.html",
            "a b:c",
        ] {
            assert_eq!(classify(value), SchemeClass::Relative, "{value}");
        }
    }

    #[test]
    fn scrub_reaches_nested_url_fields() -> crate::error::Result<()> {
        let feed = crate::parse(
            br#"<rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:thr="http://purl.org/syndication/thread/1.0">
<channel>
<podcast:follow url="javascript:f" platform="p"/>
<item>
<title xml:base="javascript:t/">t</title>
<enclosure url="javascript:e" type="a/b" length="1"/>
<thr:in-reply-to ref="r" href="javascript:r" source="javascript:s"/>
<podcast:alternateEnclosure type="a/b"><podcast:source uri="javascript:a"/></podcast:alternateEnclosure>
<podcast:value type="lightning" method="keysend">
<podcast:valueTimeSplit startTime="1" duration="2"><podcast:remoteItem feedGuid="g" feedUrl="javascript:v"/></podcast:valueTimeSplit>
</podcast:value>
<podcast:socialInteract uri="javascript:u" accountUrl="javascript:c" protocol="p"/>
<podcast:follow url="javascript:i" platform="p"/>
</item>
</channel></rss>"#,
        )?;
        let parsed = format!("{:?}{:?}", feed.feed, feed.entries);
        assert!(!parsed.contains("javascript:"), "{parsed}");
        let entry = &feed.entries[0];
        assert_eq!(entry.in_reply_to.len(), 1);
        assert!(entry.podcast.is_some());
        Ok(())
    }

    #[test]
    fn scrub_blanks_the_construct_base_and_the_enclosure_url() {
        let mut construct = TextConstruct {
            value: "t".to_string(),
            content_type: crate::types::TextType::Text,
            language: None,
            base: Some("javascript:b".into()),
            origin: crate::types::TypeOrigin::Declared,
        };
        text_construct(&mut construct);
        assert!(construct.base.is_none_or(|base| base.is_empty()));

        let mut media = Enclosure {
            url: "javascript:e".into(),
            ..Enclosure::default()
        };
        enclosure(&mut media);
        assert!(media.url.is_empty());
    }
}
