//! Behaviour pinning for #535: inputs that must keep parsing once the two
//! shadowed `DATE_FORMATS` entries are removed.

#![allow(missing_docs)]

use feedparser_rs::util::date::parse_date;
use jiff::Timestamp;

fn assert_parses_as(input: &str, expected: &str) {
    let expected: Option<Timestamp> = expected.parse().ok();
    assert!(expected.is_some(), "bad expectation for {input}");
    assert_eq!(parse_date(input), expected, "{input}");
}

#[test]
fn test_parse_date_lax_z_forms_rejected_by_rfc3339() {
    for (input, expected) in [
        ("2024-2-4T1:3:5Z", "2024-02-04T01:03:05Z"),
        ("2024-2-4T1:3:5.25Z", "2024-02-04T01:03:05.25Z"),
        ("999-12-14T10:30:45Z", "0999-12-14T10:30:45Z"),
        ("+2024-12-14T10:30:45Z", "2024-12-14T10:30:45Z"),
        ("-0001-12-14T10:30:45Z", "-000001-12-14T10:30:45Z"),
    ] {
        assert!(input.parse::<Timestamp>().is_err(), "{input}");
        assert_parses_as(input, expected);
    }
}

#[test]
fn test_parse_date_lax_offset_forms() {
    for (input, expected) in [
        ("2024-2-4T1:3:5+02:00", "2024-02-03T23:03:05Z"),
        ("2024-12-14T10:30:45+02:00:15", "2024-12-14T08:30:30Z"),
        ("2024-12-14T10:30:45.5+02:00:15", "2024-12-14T08:30:30.5Z"),
    ] {
        assert_parses_as(input, expected);
    }
}
