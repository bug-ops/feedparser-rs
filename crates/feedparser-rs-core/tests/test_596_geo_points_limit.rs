//! Acceptance tests for #596: `ParserLimits::max_geo_points` caps `GeoRSS` and GML points.

use feedparser_rs::namespace::georss::GeoType;
use feedparser_rs::{FeedError, ParsedFeed, ParserLimits, Result, parse_with_limits};
use std::fmt::Write as _;

const NS: &str =
    r#"xmlns:georss="http://www.georss.org/georss" xmlns:gml="http://www.opengis.net/gml""#;

fn pairs(n: usize) -> String {
    let mut text = String::new();
    for i in 0..n {
        let _ = write!(text, "{}.0 {}.0 ", i % 80, i % 170);
    }
    text
}

fn entry_feed(body: &str) -> String {
    format!(
        r#"<rss version="2.0" {NS}><channel><title>t</title><item>{body}</item></channel></rss>"#
    )
}

fn parse_limited(xml: &str, max: usize) -> Result<ParsedFeed> {
    parse_with_limits(
        xml.as_bytes(),
        ParserLimits::default().with_max_geo_points(max),
    )
}

fn entry_geo(feed: &ParsedFeed) -> Option<(GeoType, usize)> {
    feed.entries
        .first()?
        .r#where
        .as_ref()
        .filter(|geo| !geo.coordinates.is_empty())
        .map(|geo| (geo.geo_type, geo.coordinates.len()))
}

#[test]
fn test_tiers_order_max_geo_points() {
    assert_eq!(ParserLimits::default().max_geo_points, 10_000);
    assert_eq!(ParserLimits::strict().max_geo_points, 1_000);
    assert_eq!(ParserLimits::permissive().max_geo_points, 100_000);
}

#[test]
fn test_simple_line_is_truncated_without_bozo() -> Result<()> {
    let xml = entry_feed(&format!("<georss:line>{}</georss:line>", pairs(50)));
    let feed = parse_limited(&xml, 10)?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Line, 10)));
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn test_strict_limits_cap_a_long_line() -> Result<()> {
    let xml = entry_feed(&format!("<georss:line>{}</georss:line>", pairs(2_000)));
    let feed = parse_with_limits(xml.as_bytes(), ParserLimits::strict())?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Line, 1_000)));
    Ok(())
}

#[test]
fn test_simple_polygon_is_truncated() -> Result<()> {
    let xml = entry_feed(&format!("<georss:polygon>{}</georss:polygon>", pairs(50)));
    let feed = parse_limited(&xml, 7)?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Polygon, 7)));
    Ok(())
}

#[test]
fn test_geometry_below_the_minimum_after_truncation_is_dropped() -> Result<()> {
    for (tag, max) in [("line", 1), ("polygon", 2), ("box", 1)] {
        let text = if tag == "box" {
            "45.0 -72.0 46.0 -71.0".to_string()
        } else {
            pairs(10)
        };
        let xml = entry_feed(&format!("<georss:{tag}>{text}</georss:{tag}>"));
        let feed = parse_limited(&xml, max)?;
        assert_eq!(entry_geo(&feed), None, "{tag} with max {max}");
    }
    Ok(())
}

#[test]
fn test_invalid_token_beyond_the_cap_still_rejects_the_geometry() -> Result<()> {
    let xml = entry_feed(&format!(
        "<georss:line>{}999.0 999.0</georss:line>",
        pairs(10)
    ));
    let feed = parse_limited(&xml, 5)?;
    assert_eq!(entry_geo(&feed), None);
    Ok(())
}

#[test]
fn test_gml_poslist_is_truncated() -> Result<()> {
    let xml = entry_feed(&format!(
        "<georss:where><gml:LineString><gml:posList>{}</gml:posList></gml:LineString></georss:where>",
        pairs(50)
    ));
    let feed = parse_limited(&xml, 12)?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Line, 12)));
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn test_gml_polygon_is_truncated() -> Result<()> {
    let xml = entry_feed(&format!(
        "<georss:where><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>{}</gml:posList>\
         </gml:LinearRing></gml:exterior></gml:Polygon></georss:where>",
        pairs(50)
    ));
    let feed = parse_limited(&xml, 9)?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Polygon, 9)));
    Ok(())
}

#[test]
fn test_gml_envelope_below_the_minimum_is_dropped() -> Result<()> {
    let xml = entry_feed(
        "<georss:where><gml:Envelope><gml:lowerCorner>45.0 -72.0</gml:lowerCorner>\
         <gml:upperCorner>46.0 -71.0</gml:upperCorner></gml:Envelope></georss:where>",
    );
    assert_eq!(entry_geo(&parse_limited(&xml, 2)?), Some((GeoType::Box, 2)));
    assert_eq!(entry_geo(&parse_limited(&xml, 1)?), None);
    Ok(())
}

#[test]
fn test_feed_level_line_is_truncated() -> Result<()> {
    let xml = format!(
        r#"<rss version="2.0" {NS}><channel><title>t</title><georss:line>{}</georss:line></channel></rss>"#,
        pairs(40)
    );
    let feed = parse_limited(&xml, 6)?;
    let geo = feed
        .feed
        .r#where
        .as_ref()
        .ok_or_else(|| FeedError::Unknown("feed.where is missing".into()))?;
    assert_eq!(geo.geo_type, GeoType::Line);
    assert_eq!(geo.coordinates.len(), 6);
    Ok(())
}

#[test]
fn test_simple_box_within_the_cap_is_kept_at_entry_and_feed_level() -> Result<()> {
    let text = "45.0 -72.0 46.0 -71.0";
    let xml = entry_feed(&format!("<georss:box>{text}</georss:box>"));
    assert_eq!(entry_geo(&parse_limited(&xml, 2)?), Some((GeoType::Box, 2)));

    let xml = format!(
        r#"<rss version="2.0" {NS}><channel><title>t</title><georss:box>{text}</georss:box></channel></rss>"#
    );
    let feed = parse_limited(&xml, 2)?;
    let geo = feed
        .feed
        .r#where
        .as_ref()
        .ok_or_else(|| FeedError::Unknown("feed.where is missing".into()))?;
    assert_eq!((geo.geo_type, geo.coordinates.len()), (GeoType::Box, 2));
    Ok(())
}

#[test]
fn test_w3c_basic_geo_point_is_not_capped() -> Result<()> {
    let xml = r#"<rss version="2.0" xmlns:geo="http://www.w3.org/2003/01/geo/wgs84_pos#"><channel><title>t</title><item><geo:lat>45.0</geo:lat><geo:long>-71.0</geo:long></item></channel></rss>"#;
    let feed = parse_limited(xml, 0)?;
    assert_eq!(entry_geo(&feed), Some((GeoType::Point, 1)));
    Ok(())
}
