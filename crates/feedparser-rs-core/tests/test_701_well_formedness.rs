//! #701: documents that are not well-formed XML set bozo and keep the data.

use feedparser_rs::{Result, parse};

const OPEN: &str = "<rss version=\"2.0\"><channel><item><title>T</title>";
const CLOSE: &str = "</item></channel></rss>";

fn assert_bozo(xml: &str) -> Result<()> {
    let feed = parse(xml.as_bytes())?;
    assert!(feed.bozo, "{xml:?}");
    assert!(
        feed.bozo_exception
            .as_deref()
            .is_some_and(|m| !m.is_empty())
    );
    assert_eq!(feed.entries.len(), 1, "{xml:?}");
    Ok(())
}

#[test]
fn parse_missing_root_end_tag_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}</item></channel>"))
}

#[test]
fn parse_content_after_root_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}{CLOSE}<x/>garbage"))
}

#[test]
fn parse_less_than_in_attribute_value_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}<foo a=\"<\"/>{CLOSE}"))
}

#[test]
fn parse_less_than_inside_tag_sets_bozo() -> Result<()> {
    assert_bozo(&format!(
        "{OPEN}<guid is<PermaLink=\"false\">g</guid>{CLOSE}"
    ))
}

#[test]
fn parse_undeclared_prefix_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}<zz:foo>1</zz:foo>{CLOSE}"))
}

#[test]
fn parse_control_character_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}<description>a\u{1}b</description>{CLOSE}"))
}

#[test]
fn parse_cdata_end_marker_in_text_sets_bozo() -> Result<()> {
    assert_bozo(&format!("{OPEN}<description>a]]>b</description>{CLOSE}"))
}

#[test]
fn parse_well_formed_edge_cases_stay_clean() -> Result<()> {
    for body in [
        "<w xmlns:zz=\"urn:z\"><zz:foo>1</zz:foo></w>",
        "<description>a\tb\r\nc > d</description>",
        "<description><![CDATA[a]]></description>",
    ] {
        let feed = parse(format!("{OPEN}{body}{CLOSE}\n<!-- end -->\n").as_bytes())?;
        assert!(!feed.bozo, "{body}: {:?}", feed.bozo_exception);
    }
    Ok(())
}
