//! #643: Atom xhtml constructs honour `max_nesting_depth` and `max_text_length` while reading.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse_with_limits};

fn parse_xhtml(xhtml: &str, limits: ParserLimits) -> Result<ParsedFeed> {
    let xml = format!(
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><content type="xhtml">{xhtml}</content></entry></feed>"#
    );
    parse_with_limits(xml.as_bytes(), limits)
}

fn content_value(feed: &ParsedFeed) -> &str {
    feed.entries[0]
        .content
        .first()
        .map_or("", |content| content.value.as_str())
}

fn nested_bold(levels: usize) -> String {
    format!(
        "<div>{}x{}</div>",
        "<b>".repeat(levels),
        "</b>".repeat(levels)
    )
}

#[test]
fn deep_nesting_sets_bozo_and_is_cut_at_the_limit() -> Result<()> {
    let limits = ParserLimits::default();
    let feed = parse_xhtml(&nested_bold(500), limits)?;
    assert!(feed.bozo);
    let value = content_value(&feed);
    assert!(
        value.matches("<b>").count() < limits.max_nesting_depth,
        "{}",
        value.len()
    );
    assert!(!value.contains('x'));
    Ok(())
}

#[test]
fn nesting_within_the_limit_is_kept_without_bozo() -> Result<()> {
    let feed = parse_xhtml(&nested_bold(20), ParserLimits::default())?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(content_value(&feed).matches("<b>").count(), 20);
    assert!(content_value(&feed).contains('x'));
    Ok(())
}

#[test]
fn siblings_after_a_dropped_element_are_kept() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(6);
    let feed = parse_xhtml(
        "<div><i><i><i><i>deep</i></i></i></i><p>after</p></div>",
        limits,
    )?;
    assert!(feed.bozo);
    let value = content_value(&feed);
    assert!(value.contains("<p>after</p>"), "{value}");
    assert!(!value.contains("deep"), "{value}");
    Ok(())
}

#[test]
fn oversized_text_is_cut_and_sets_bozo() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(100);
    let feed = parse_xhtml(&format!("<div>{}</div>", "a".repeat(10_000)), limits)?;
    assert!(feed.bozo);
    assert_eq!(content_value(&feed), "a".repeat(100));
    Ok(())
}

#[test]
fn oversized_markup_is_bounded_and_sets_bozo() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(200);
    let feed = parse_xhtml(&format!("<div>{}</div>", "<b>x</b>".repeat(5_000)), limits)?;
    assert!(feed.bozo);
    let value = content_value(&feed);
    assert!(value.len() <= 200, "{}", value.len());
    assert!(value.starts_with("<b>x</b>"));
    Ok(())
}

#[test]
fn oversized_cdata_is_cut_at_a_char_boundary() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(101);
    let feed = parse_xhtml(
        &format!("<div><![CDATA[{}]]></div>", "é".repeat(5_000)),
        limits,
    )?;
    assert!(feed.bozo);
    assert_eq!(content_value(&feed), "é".repeat(50));
    Ok(())
}

#[test]
fn content_after_the_budget_is_spent_still_marks_a_broken_wrapper() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(10);
    let feed = parse_xhtml("<div>0123456789</div>tail", limits)?;
    assert!(feed.bozo);
    assert!(content_value(&feed).starts_with("<div>01234"));
    assert!(!content_value(&feed).contains("tail"));
    Ok(())
}

#[test]
fn content_that_exactly_fits_is_kept_without_bozo() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(10);
    let feed = parse_xhtml("<div>0123456789</div>", limits)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(content_value(&feed), "0123456789");
    Ok(())
}

#[test]
fn every_over_deep_element_is_dropped_and_siblings_between_are_kept() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(6);
    let feed = parse_xhtml(
        "<div><i><i>x</i></i><p>k1</p><i><i>y</i></i><p>k2</p></div>",
        limits,
    )?;
    assert!(feed.bozo);
    let value = content_value(&feed);
    assert!(
        value.contains("<p>k1</p>") && value.contains("<p>k2</p>"),
        "{value}"
    );
    assert!(!value.contains('x') && !value.contains('y'), "{value}");
    Ok(())
}

#[test]
fn only_elements_at_the_depth_limit_are_dropped() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(6);
    let feed = parse_xhtml("<div><i><i>x</i></i></div>", limits)?;
    assert_eq!(content_value(&feed).matches("<i>").count(), 1);

    let limits = ParserLimits::default().with_max_nesting_depth(7);
    let feed = parse_xhtml("<div><i><i>x</i></i></div>", limits)?;
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    assert_eq!(content_value(&feed).matches("<i>").count(), 2);
    Ok(())
}

#[test]
fn only_real_content_past_the_budget_sets_bozo() -> Result<()> {
    let limits = ParserLimits::default().with_max_text_length(9);
    for (tail, bozo) in [
        (" ", false),
        ("\n  ", false),
        ("<!--c-->", false),
        ("<![CDATA[ ]]>", false),
        ("<b/>", true),
        ("<b>x</b>", true),
        ("&amp;", true),
        ("<![CDATA[x]]>", true),
        ("z", true),
    ] {
        let feed = parse_xhtml(&format!("<div><p>01</p>{tail}</div>"), limits)?;
        assert_eq!(feed.bozo, bozo, "tail {tail:?}: {:?}", feed.bozo_exception);
        assert_eq!(content_value(&feed), "<p>01</p>", "tail {tail:?}");
    }
    Ok(())
}
