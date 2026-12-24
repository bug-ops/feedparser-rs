//! #741: a conventional prefix is honoured at every position, whatever URI an element
//! rebinds it to, unless that URI names another vocabulary.

use feedparser_rs::{ParsedFeed, Result, parse};

const MEDIA: &str = "http://search.yahoo.com/mrss/";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";

fn rss(declarations: &str, channel: &str) -> Result<ParsedFeed> {
    parse(
        format!("<rss version=\"2.0\" {declarations}><channel>{channel}</channel></rss>")
            .as_bytes(),
    )
}

fn media_urls(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries[0]
        .media_content
        .iter()
        .map(|c| c.url.as_str())
        .collect()
}

#[test]
fn rebound_media_prefix_is_read_on_a_direct_child_and_in_a_group() -> Result<()> {
    for uri in [
        "urn:other",
        "",
        "http://www.rssboard.org/media-rss",
        "http://video.search.yahoo.com/mrss",
    ] {
        let element = format!("<media:content xmlns:media=\"{uri}\" url=\"http://a/x\"/>");
        for body in [
            element.clone(),
            format!("<media:group>{element}</media:group>"),
        ] {
            let feed = rss(
                &format!("xmlns:media=\"{MEDIA}\""),
                &format!("<item>{body}</item>"),
            )?;
            assert_eq!(media_urls(&feed), ["http://a/x"], "{body}");
            assert!(!feed.bozo, "{body}");
        }
    }
    Ok(())
}

#[test]
fn rebound_prefix_is_read_on_channel_and_item_children() -> Result<()> {
    let feed = rss(
        &format!("xmlns:itunes=\"{ITUNES}\" xmlns:dc=\"{DC}\""),
        "<itunes:author xmlns:itunes=\"urn:other\">x</itunes:author>\
         <item><dc:creator xmlns:dc=\"http://purl.org/dc/elements/1.0/\">y</dc:creator></item>",
    )?;
    assert_eq!(feed.feed.author.as_deref(), Some("x"));
    assert_eq!(feed.entries[0].dc_creator.as_deref(), Some("y"));
    Ok(())
}

#[test]
fn rebound_prefix_is_read_in_a_nested_itunes_category() -> Result<()> {
    let feed = rss(
        &format!("xmlns:itunes=\"{ITUNES}\""),
        "<itunes:category text=\"Tech\">\
         <itunes:category xmlns:itunes=\"urn:other\" text=\"Sub\"/></itunes:category>",
    )?;
    let category = feed.feed.itunes.as_ref().and_then(|i| i.categories.first());
    assert_eq!(category.and_then(|c| c.subcategory.as_deref()), Some("Sub"));
    Ok(())
}

#[test]
fn rebound_prefix_is_read_in_atom_and_rss10_entries() -> Result<()> {
    let child = "<dc:creator xmlns:dc=\"urn:other\">y</dc:creator>";
    let atom = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:dc=\"{DC}\"><entry>{child}</entry></feed>"
    );
    let rss10 = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns=\"http://purl.org/rss/1.0/\" xmlns:dc=\"{DC}\"><item>{child}</item></rdf:RDF>"
    );
    for input in [atom, rss10] {
        let feed = parse(input.as_bytes())?;
        assert_eq!(feed.entries[0].dc_creator.as_deref(), Some("y"), "{input}");
    }
    Ok(())
}

#[test]
fn a_prefix_rebound_to_another_vocabulary_follows_the_uri() -> Result<()> {
    let element = format!("<media:creator xmlns:media=\"{DC}\">y</media:creator>");
    let feed = rss(
        &format!("xmlns:media=\"{MEDIA}\""),
        &format!("<item>{element}</item>"),
    )?;
    assert_eq!(feed.entries[0].dc_creator.as_deref(), Some("y"));
    Ok(())
}
