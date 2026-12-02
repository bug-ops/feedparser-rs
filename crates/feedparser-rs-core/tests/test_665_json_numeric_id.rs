//! #665: a numeric JSON Feed item id is stringified; any other wrong type sets bozo.

use feedparser_rs::{Result, parse};

fn first_id(id: &str) -> Result<(Option<String>, bool)> {
    let data = format!(
        r#"{{"version":"https://jsonfeed.org/version/1.1","title":"n","items":[{{"id":{id},"content_text":"a"}}]}}"#
    );
    let feed = parse(data.as_bytes())?;
    Ok((
        feed.entries
            .first()
            .and_then(|e| e.id.as_deref())
            .map(str::to_owned),
        feed.bozo,
    ))
}

#[test]
fn numeric_ids_become_strings_without_bozo() -> Result<()> {
    for (raw, expected) in [("123", "123"), ("4.5", "4.5"), ("-7", "-7")] {
        assert_eq!(first_id(raw)?, (Some(expected.to_owned()), false), "{raw}");
    }
    assert_eq!(
        first_id("18446744073709551615")?,
        (Some(u64::MAX.to_string()), false)
    );
    Ok(())
}

#[test]
fn string_id_is_unchanged() -> Result<()> {
    assert_eq!(first_id(r#""abc""#)?, (Some("abc".to_owned()), false));
    Ok(())
}

#[test]
fn wrongly_typed_ids_set_bozo_and_keep_the_entry() -> Result<()> {
    for raw in ["true", "[]", "[1]", "{}", r#"{"a":1}"#] {
        assert_eq!(first_id(raw)?, (None, true), "{raw}");
    }
    Ok(())
}

#[test]
fn null_id_reads_as_absent() -> Result<()> {
    assert_eq!(first_id("null")?, (None, false));
    Ok(())
}

#[test]
fn absent_id_is_not_an_error() -> Result<()> {
    let data = br#"{"version":"https://jsonfeed.org/version/1.1","items":[{"content_text":"a"}]}"#;
    let feed = parse(data)?;
    assert!(!feed.bozo);
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}

#[test]
fn numbers_that_lose_digits_are_mistyped() -> Result<()> {
    for raw in [
        "12345678901234567890123",
        "1e22",
        "-12345678901234567890123",
    ] {
        assert_eq!(first_id(raw)?, (None, true), "{raw}");
    }
    assert_eq!(
        first_id("-9223372036854775808")?,
        (Some("-9223372036854775808".to_owned()), false)
    );
    Ok(())
}
