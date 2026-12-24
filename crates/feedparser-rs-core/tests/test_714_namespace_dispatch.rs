//! #714: a namespaced item element means the same thing in RSS 2.0, RSS 1.0 and Atom.

use feedparser_rs::{Entry, ParsedFeed, Result, parse};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:media="http://search.yahoo.com/mrss/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:georss="http://www.georss.org/georss" xmlns:geo="http://www.w3.org/2003/01/geo/wgs84_pos#" xmlns:slash="http://purl.org/rss/1.0/modules/slash/" xmlns:wfw="http://wellformedweb.org/CommentAPI/" xmlns:thr="http://purl.org/syndication/thread/1.0" xmlns:cc="http://creativecommons.org/ns#" xmlns:atom="http://www.w3.org/2005/Atom" xmlns:n-atom="http://www.w3.org/2005/Atom" xmlns:n-atom03="http://purl.org/atom/ns#" xmlns:n-dc="http://purl.org/dc/elements/1.1/" xmlns:n-content="http://purl.org/rss/1.0/modules/content/" xmlns:n-media="http://search.yahoo.com/mrss/" xmlns:n-itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:n-podcast="https://podcastindex.org/namespace/1.0" xmlns:n-georss="http://www.georss.org/georss" xmlns:n-geo="http://www.w3.org/2003/01/geo/wgs84_pos#" xmlns:n-slash="http://purl.org/rss/1.0/modules/slash/" xmlns:n-wfw="http://wellformedweb.org/CommentAPI/" xmlns:n-thr="http://purl.org/syndication/thread/1.0" xmlns:n-cc="http://creativecommons.org/ns#" xmlns:n-ccm="http://backend.userland.com/creativeCommonsRssModule""#;

fn entries(element: &str) -> Result<[Entry; 3]> {
    let documents = [
        format!("<rss version=\"2.0\" {NS}><channel><item>{element}</item></channel></rss>"),
        format!(
            "<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" {NS}><channel/><item>{element}</item></rdf:RDF>"
        ),
        format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><entry>{element}</entry></feed>"),
    ];
    let mut out: [Entry; 3] = Default::default();
    for (slot, document) in out.iter_mut().zip(documents) {
        *slot = parse(document.as_bytes())?.entries.remove(0);
    }
    Ok(out)
}

fn assert_same(element: &str, view: fn(&Entry) -> String) -> Result<()> {
    let [rss2, rss1, atom] = entries(element)?;
    let empty = view(&Entry::default());
    let expected = view(&rss2);
    let seen = [view(&rss1), view(&atom)];
    assert!(
        seen.iter().all(|v| *v != empty) && expected != empty,
        "{element}: not extracted: rss2={expected} rss1={} atom={}",
        seen[0],
        seen[1]
    );
    assert_eq!(seen[0], expected, "{element}: rss 1.0");
    assert_eq!(seen[1], expected, "{element}: atom");
    Ok(())
}

macro_rules! same {
    ($($name:ident: $element:expr, $view:expr;)*) => {$(
        #[test]
        fn $name() -> Result<()> {
            assert_same($element, $view)
        }
    )*};
}

same! {
    dispatch_dc_creator_matches: "<dc:creator>N</dc:creator>",
        |e| format!("{:?}{:?}", e.author, e.dc_creator);
    dispatch_content_encoded_matches: "<content:encoded>&lt;p&gt;x&lt;/p&gt;</content:encoded>",
        |e| format!("{:?}", e.content.iter().map(|c| c.value.as_str()).collect::<Vec<_>>());
    dispatch_media_thumbnail_matches: "<media:thumbnail url=\"http://a/t\"/>",
        |e| format!("{:?}", e.media_thumbnail);
    dispatch_media_content_matches: "<media:content url=\"http://a/m\"/>",
        |e| format!("{:?}", e.media_content);
    dispatch_itunes_duration_matches: "<itunes:duration>10</itunes:duration>",
        |e| format!("{:?}", e.itunes.as_ref().and_then(|i| i.duration.as_deref()));
    dispatch_podcast_transcript_matches: "<podcast:transcript url=\"http://a/t\" type=\"text/vtt\"/>",
        |e| format!("{:?}", e.podcast_transcripts);
    dispatch_georss_point_matches: "<georss:point>1 2</georss:point>",
        |e| format!("{:?}", e.r#where);
    dispatch_geo_lat_matches: "<geo:lat>1</geo:lat>", |e| format!("{:?}", e.geo_lat);
    dispatch_slash_comments_matches: "<slash:comments>3</slash:comments>",
        |e| format!("{:?}", e.slash_comments);
    dispatch_wfw_comment_rss_matches: "<wfw:commentRss>http://a/c</wfw:commentRss>",
        |e| format!("{:?}", e.wfw_comment_rss);
    dispatch_thr_total_matches: "<thr:total>3</thr:total>", |e| format!("{:?}", e.thr_total);
    dispatch_cc_license_matches: "<cc:license>http://a/l</cc:license>",
        |e| format!("{:?}{:?}", e.license, e.links.iter().filter(|l| l.rel.as_deref() == Some("license")).collect::<Vec<_>>());
    dispatch_bare_license_matches: "<license>http://a/l</license>",
        |e| format!("{:?}", e.license);
    dispatch_atom_updated_matches: "<atom:updated>2026-01-02T03:04:05Z</atom:updated>",
        |e| format!("{:?}", e.updated);
}

// Prefixes nobody conventionally uses, so only the namespace URI can identify them.
same! {
    dispatch_uri_atom_matches: "<n-atom:updated>2026-01-02T03:04:05Z</n-atom:updated>",
        |e| format!("{:?}", e.updated);
    dispatch_uri_atom03_matches: "<n-atom03:updated>2026-01-02T03:04:05Z</n-atom03:updated>",
        |e| format!("{:?}", e.updated);
    dispatch_uri_dc_matches: "<n-dc:creator>N</n-dc:creator>",
        |e| format!("{:?}{:?}", e.author, e.dc_creator);
    dispatch_uri_content_matches: "<n-content:encoded>x</n-content:encoded>",
        |e| format!("{:?}", e.content.iter().map(|c| c.value.as_str()).collect::<Vec<_>>());
    dispatch_uri_itunes_matches: "<n-itunes:duration>10</n-itunes:duration>",
        |e| format!("{:?}", e.itunes.as_ref().and_then(|i| i.duration.as_deref()));
    dispatch_uri_georss_matches: "<n-georss:point>1 2</n-georss:point>",
        |e| format!("{:?}", e.r#where);
    dispatch_uri_geo_matches: "<n-geo:lat>1</n-geo:lat>",
        |e| format!("{:?}", e.geo_lat);
    dispatch_uri_slash_matches: "<n-slash:comments>3</n-slash:comments>",
        |e| format!("{:?}", e.slash_comments);
    dispatch_uri_wfw_matches: "<n-wfw:commentRss>http://a/c</n-wfw:commentRss>",
        |e| format!("{:?}", e.wfw_comment_rss);
    dispatch_uri_thr_matches: "<n-thr:total>3</n-thr:total>",
        |e| format!("{:?}", e.thr_total);
    dispatch_uri_cc_matches: "<n-cc:license>http://a/l</n-cc:license>",
        |e| format!("{:?}{:?}", e.license, e.links.iter().filter(|l| l.rel.as_deref() == Some("license")).collect::<Vec<_>>());
    dispatch_uri_ccm_matches: "<n-ccm:license>http://a/l</n-ccm:license>",
        |e| format!("{:?}{:?}", e.license, e.links.iter().filter(|l| l.rel.as_deref() == Some("license")).collect::<Vec<_>>());
    dispatch_uri_media_matches: "<n-media:thumbnail url=\"http://a/t\"/>",
        |e| format!("{:?}", e.media_thumbnail);
    dispatch_uri_podcast_matches: "<n-podcast:transcript url=\"http://a/t\" type=\"text/vtt\"/>",
        |e| format!("{:?}", e.podcast_transcripts);
}

const RSS10_CORE_URIS: [&str; 2] = [
    "http://purl.org/rss/1.0/",
    "http://my.netscape.com/rdf/simple/0.9/",
];

/// An RSS 1.0 (or 0.90) document whose core elements all carry the `rss` prefix.
fn prefixed_rss10(uri: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            "<rdf:RDF xmlns=\"{uri}\" xmlns:rss=\"{uri}\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rss:channel><rss:title>C</rss:title><rss:link>http://a/c</rss:link><rss:description>CD</rss:description></rss:channel><rss:item><rss:title>T</rss:title><rss:link>http://a/i</rss:link><rss:description>D</rss:description></rss:item></rdf:RDF>"
        )
        .as_bytes(),
    )
}

#[test]
fn parse_rss10_prefixed_item_elements_stay_core_fields() -> Result<()> {
    for uri in RSS10_CORE_URIS {
        let feed = prefixed_rss10(uri)?;
        assert_eq!(feed.entries.len(), 1, "{uri}");
        let item = &feed.entries[0];
        let fields = [
            item.title.as_deref(),
            item.link.as_deref(),
            item.summary.as_deref(),
        ];
        assert_eq!(fields, [Some("T"), Some("http://a/i"), Some("D")], "{uri}");
    }
    Ok(())
}

#[test]
fn parse_rss10_prefixed_channel_elements_stay_core_fields() -> Result<()> {
    for uri in RSS10_CORE_URIS {
        let meta = prefixed_rss10(uri)?.feed;
        let fields = [
            meta.title.as_deref(),
            meta.link.as_deref(),
            meta.subtitle.as_deref(),
        ];
        assert_eq!(fields, [Some("C"), Some("http://a/c"), Some("CD")], "{uri}");
    }
    Ok(())
}
