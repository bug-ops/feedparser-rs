//! #688: a numeric id outside the `f64` range does not drop items.

use feedparser_rs::{Result, parse};

fn feed(id: &str) -> String {
    format!(
        r#"{{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{{"id":"a"}},{{"id":{id}}},{{"id":"c"}}]}}"#
    )
}

#[test]
fn parse_out_of_range_numeric_id_keeps_every_item() -> Result<()> {
    let huge = "1".repeat(400);
    let parsed = parse(feed(&huge).as_bytes())?;
    let ids: Vec<_> = parsed
        .entries
        .iter()
        .filter_map(|e| e.id.as_deref())
        .collect();
    assert_eq!(ids, ["a", huge.as_str(), "c"]);
    let in_range = parse(feed("7").as_bytes())?;
    assert_eq!(parsed.bozo, in_range.bozo);
    assert_eq!(parsed.bozo_exception, in_range.bozo_exception);
    Ok(())
}
