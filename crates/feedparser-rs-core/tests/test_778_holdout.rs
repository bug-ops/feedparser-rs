//! Holdout tests for #778.

use feedparser_rs::util::sanitize::sanitize_feed;
use feedparser_rs::{ParseOptions, ParserLimits, Result, parse, parse_with_options};

const NS: &str = "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
    xmlns:media=\"http://search.yahoo.com/mrss/\" \
    xmlns:atom=\"http://www.w3.org/2005/Atom\"";

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[test]
fn parse_keeps_bracket_with_equals_in_every_format_field() -> Result<()> {
    let value = "a<b then c=2 > d";
    let kept = escape(value);
    let atom = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><entry>\
         <dc:rights>{kept}</dc:rights></entry></feed>"
    );
    let rss = format!(
        "<rss version=\"2.0\" {NS}><channel><item><description>{kept}</description>\
         <dc:rights>{kept}</dc:rights></item></channel></rss>"
    );
    let rdf = format!(
        "<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><channel><title>t</title>\
         </channel><item><title>{kept}</title></item></rdf:RDF>"
    );
    let feed = parse(atom.as_bytes())?;
    assert_eq!(feed.entries[0].dc_rights.as_deref(), Some(kept.as_str()));
    let feed = parse(rss.as_bytes())?;
    assert_eq!(feed.entries[0].summary.as_deref(), Some(kept.as_str()));
    assert_eq!(feed.entries[0].dc_rights.as_deref(), Some(kept.as_str()));
    let feed = parse(rdf.as_bytes())?;
    assert_eq!(feed.entries[0].title.as_deref(), Some(kept.as_str()));
    Ok(())
}

#[test]
fn parse_strips_tag_in_atom_summary_with_declared_html_type() -> Result<()> {
    let value = escape("Vec<Title> guide");
    let xml = format!(
        "<rss version=\"2.0\" {NS}><channel><item>\
         <atom:summary type=\"html\">{value}</atom:summary></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    assert_eq!(feed.entries[0].summary.as_deref(), Some("Vec guide"));
    Ok(())
}

#[test]
fn sanitize_feed_keeps_atom_fallback_title_and_feed_values() -> Result<()> {
    let value = escape("Vec<Title> here");
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" {NS}><dc:title>{value}</dc:title>\
         <itunes:summary>{value}</itunes:summary></feed>"
    );
    let options = ParseOptions::default().with_sanitize_html(false);
    let mut late = parse_with_options(xml.as_bytes(), &options)?;
    sanitize_feed(&mut late, &ParserLimits::default());
    let feed = parse(xml.as_bytes())?;
    for feed in [&feed, &late] {
        assert_eq!(feed.feed.title.as_deref(), Some(value.as_str()));
        assert_eq!(feed.feed.summary.as_deref(), Some(value.as_str()));
    }
    Ok(())
}
