//! #702: a stray container end tag does not drop the items that follow.

use feedparser_rs::{Result, parse};

fn titles(xml: &str) -> Result<(bool, Vec<String>)> {
    let feed = parse(xml.as_bytes())?;
    let titles = feed
        .entries
        .iter()
        .filter_map(|e| e.title.clone())
        .collect();
    Ok((feed.bozo, titles))
}

fn rss(between: &str) -> String {
    format!(
        "<rss version=\"2.0\"><channel><item><title>A</title></item>{between}<item><title>B</title></item></channel></rss>"
    )
}

#[test]
fn parse_stray_channel_and_rss_end_tags_keep_later_items() -> Result<()> {
    for stray in ["</channel>", "</rss>"] {
        assert_eq!(
            titles(&rss(stray))?,
            (true, vec!["A".into(), "B".into()]),
            "{stray}"
        );
    }
    Ok(())
}

#[test]
fn parse_stray_feed_end_tag_keeps_later_entries() -> Result<()> {
    let xml = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>A</title></entry></feed><entry><title>B</title></entry></feed>";
    assert_eq!(titles(xml)?, (true, vec!["A".into(), "B".into()]));
    Ok(())
}

#[test]
fn parse_many_stray_end_tags_keep_later_items() -> Result<()> {
    let start = std::time::Instant::now();
    let (bozo, found) = titles(&rss(&"</channel>".repeat(10_000)))?;
    assert_eq!((bozo, found), (true, vec!["A".into(), "B".into()]));
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
    Ok(())
}

#[test]
fn parse_rss10_items_after_channel_end_stay_well_formed() -> Result<()> {
    let xml = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns=\"http://purl.org/rss/1.0/\"><channel><title>T</title></channel><item><title>A</title></item><item><title>B</title></item></rdf:RDF>";
    assert_eq!(titles(xml)?, (false, vec!["A".into(), "B".into()]));
    Ok(())
}

#[test]
fn parse_item_inside_trailing_comment_is_not_a_defect() -> Result<()> {
    let xml = format!("{}<!-- </channel><item> -->", rss(""));
    assert_eq!(titles(&xml)?, (false, vec!["A".into(), "B".into()]));
    Ok(())
}
