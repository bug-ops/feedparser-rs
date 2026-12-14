//! #723: a namespaced feed element means the same thing in RSS 2.0, RSS 1.0 and Atom.

use feedparser_rs::{FeedMeta, ParsedFeed, Result, parse};

const NS: &str = r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:media="http://search.yahoo.com/mrss/" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:georss="http://www.georss.org/georss" xmlns:sy="http://purl.org/rss/1.0/modules/syndication/" xmlns:cc="http://creativecommons.org/ns#" xmlns:creativeCommons="http://backend.userland.com/creativeCommonsRssModule" xmlns:atom="http://www.w3.org/2005/Atom" xmlns:n-itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:n-sy="http://purl.org/rss/1.0/modules/syndication/""#;

/// The same element at channel or feed level of RSS 2.0, RSS 1.0 and Atom.
fn feeds(element: &str) -> Result<[ParsedFeed; 3]> {
    Ok([
        parse(format!("<rss version=\"2.0\" {NS}><channel>{element}</channel></rss>").as_bytes())?,
        parse(format!("<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" {NS}><channel>{element}</channel></rdf:RDF>").as_bytes())?,
        parse(format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}>{element}</feed>").as_bytes())?,
    ])
}

fn assert_same(element: &str, view: fn(&FeedMeta) -> String) -> Result<()> {
    let [rss2, rss1, atom] = feeds(element)?;
    let empty = view(&FeedMeta::default());
    let seen = [view(&rss2.feed), view(&rss1.feed), view(&atom.feed)];
    assert!(
        seen.iter().all(|v| *v != empty),
        "{element}: not extracted: rss2={} rss1={} atom={}",
        seen[0],
        seen[1],
        seen[2]
    );
    assert_eq!(seen[1], seen[0], "{element}: rss 1.0");
    assert_eq!(seen[2], seen[0], "{element}: atom");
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
    feed_dispatch_dc_creator: "<dc:creator>N</dc:creator>",
        |f| format!("{:?}{:?}", f.author, f.dc_creator);
    feed_dispatch_dc_rights: "<dc:rights>R</dc:rights>",
        |f| format!("{:?}{:?}", f.rights, f.dc_rights);
    feed_dispatch_media_thumbnail: "<media:thumbnail url=\"http://a/t\"/>",
        |f| format!("{:?}", f.media_thumbnail);
    feed_dispatch_media_content: "<media:content url=\"http://a/m\"/>",
        |f| format!("{:?}", f.media_content);
    feed_dispatch_media_keywords: "<media:keywords>a, b</media:keywords>",
        |f| format!("{:?}{:?}", f.media_keywords, f.tags);
    feed_dispatch_itunes_author: "<itunes:author>A</itunes:author>",
        |f| format!("{:?}", f.itunes.as_ref().and_then(|i| i.author.as_deref()));
    feed_dispatch_itunes_inline_prefix: "<i:author xmlns:i=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">A</i:author>",
        |f| format!("{:?}", f.itunes.as_ref().and_then(|i| i.author.as_deref()));
    feed_dispatch_podcast_guid: "<podcast:guid>g</podcast:guid>",
        |f| format!("{:?}", f.podcast.as_ref().and_then(|p| p.guid.as_deref()));
    feed_dispatch_georss_point: "<georss:point>1 2</georss:point>",
        |f| format!("{:?}", f.r#where);
    feed_dispatch_syndication: "<sy:updatePeriod>daily</sy:updatePeriod>",
        |f| format!("{:?}", f.syndication);
    feed_dispatch_syndication_aliased_prefix: "<n-sy:updateFrequency>2</n-sy:updateFrequency>",
        |f| format!("{:?}", f.syndication);
    feed_dispatch_cc_license: "<cc:license rdf:resource=\"http://a/l\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>",
        |f| format!("{:?}{:?}", f.license, f.links.iter().filter(|l| l.rel.as_deref() == Some("license")).map(|l| l.href.to_string()).collect::<Vec<_>>());
    feed_dispatch_creative_commons_license: "<creativeCommons:license>http://a/l</creativeCommons:license>",
        |f| format!("{:?}{:?}", f.license, f.links.iter().filter(|l| l.rel.as_deref() == Some("license")).map(|l| l.href.to_string()).collect::<Vec<_>>());
    feed_dispatch_atom_hub_link: "<atom:link rel=\"hub\" href=\"http://a/hub\"/>",
        |f| format!("{:?}", f.links.iter().filter(|l| l.rel.as_deref() == Some("hub")).map(|l| l.href.to_string()).collect::<Vec<_>>().first());
    feed_dispatch_unprefixed_itunes_fallback: "<explicit>yes</explicit>",
        |f| format!("{:?}", f.itunes.as_ref().and_then(|i| i.explicit));
}

#[test]
fn feed_dispatch_license_also_adds_a_license_link() -> Result<()> {
    for element in [
        "<creativeCommons:license>http://a/l</creativeCommons:license>",
        "<cc:license rdf:resource=\"http://a/l\" xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>",
    ] {
        for feed in feeds(element)? {
            let links: Vec<&str> = feed
                .feed
                .links
                .iter()
                .filter(|l| l.rel.as_deref() == Some("license"))
                .map(|l| l.href.as_str())
                .collect();
            assert_eq!(
                feed.feed.license.as_deref(),
                Some("http://a/l"),
                "{element}"
            );
            assert_eq!(links, ["http://a/l"], "{element}: {:?}", feed.version);
        }
    }
    Ok(())
}
