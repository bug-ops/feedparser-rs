//! #704: BOM-less UTF-16 and the Python `macroman` codec aliases are decoded.

use feedparser_rs::{Result, parse};

fn utf16(big_endian: bool, bom: bool) -> Vec<u8> {
    let text = "<?xml version=\"1.0\" encoding=\"utf-16\"?><rss version=\"2.0\"><channel><title>h\u{e9}llo</title></channel></rss>";
    bom.then_some(0xFEFF)
        .into_iter()
        .chain(text.encode_utf16())
        .flat_map(|u| {
            if big_endian {
                u.to_be_bytes()
            } else {
                u.to_le_bytes()
            }
        })
        .collect()
}

#[test]
fn parse_bomless_utf16_is_decoded_like_the_bom_variant() -> Result<()> {
    for big_endian in [false, true] {
        let feed = parse(&utf16(big_endian, false))?;
        assert_eq!(
            feed.feed.title.as_deref(),
            Some("h\u{e9}llo"),
            "big_endian={big_endian}"
        );
        assert_eq!(feed.encoding, parse(&utf16(big_endian, true))?.encoding);
    }
    Ok(())
}

#[test]
fn parse_macroman_aliases_are_decoded_as_mac_roman() -> Result<()> {
    for label in ["macroman", "mac_roman", "mac-roman", "MacRoman"] {
        let mut xml = format!(
            "<?xml version=\"1.0\" encoding=\"{label}\"?><rss version=\"2.0\"><channel><title>h"
        )
        .into_bytes();
        xml.push(0x8E);
        xml.extend_from_slice(b"llo</title></channel></rss>");
        let feed = parse(&xml)?;
        assert_eq!(feed.feed.title.as_deref(), Some("h\u{e9}llo"), "{label}");
    }
    Ok(())
}
