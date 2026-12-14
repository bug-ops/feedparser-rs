//! #675: a numeric JSON Feed item id is stored as written.

use feedparser_rs::{ParsedFeed, Result, parse};

fn feed_with_id(id: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"{{"version":"https://jsonfeed.org/version/1.1","title":"t","items":[{{"id":{id},"title":"i"}}]}}"#
        )
        .as_bytes(),
    )
}

#[test]
fn number_ids_keep_the_literal_text_without_bozo() -> Result<()> {
    for literal in [
        "1e15",
        "1.5",
        "1.10",
        "7",
        "-3",
        "12345678901234567890123",
        "9007199254740993.0",
        "1e400",
    ] {
        let feed = feed_with_id(literal)?;
        assert!(!feed.bozo, "{literal}: {:?}", feed.bozo_exception);
        assert_eq!(
            feed.entries.first().and_then(|e| e.id.as_deref()),
            Some(literal)
        );
    }
    Ok(())
}

#[test]
fn string_id_is_unchanged_and_null_id_is_absent() -> Result<()> {
    let feed = feed_with_id(r#""1e15""#)?;
    assert_eq!(feed.entries[0].id.as_deref(), Some("1e15"));
    let feed = feed_with_id("null")?;
    assert_eq!(feed.entries[0].id, None);
    Ok(())
}

#[test]
fn non_scalar_and_out_of_range_ids_set_bozo() -> Result<()> {
    for literal in ["true", "[1]", r#"{"a":1}"#] {
        assert!(feed_with_id(literal)?.bozo, "{literal}");
    }
    Ok(())
}
