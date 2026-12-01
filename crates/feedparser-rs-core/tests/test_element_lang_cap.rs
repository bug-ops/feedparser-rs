//! The 64-byte language cap applies to `xml:lang` on an Atom `<content>` element
//! itself, in both the open and the self-closing form.

use feedparser_rs::{Result, parse};

#[test]
fn test_atom_content_element_language_cap() -> Result<()> {
    for (length, kept) in [(64, true), (65, false)] {
        let tag = "a".repeat(length);
        for content in [
            format!(r#"<content xml:lang="{tag}">c</content>"#),
            format!(r#"<content xml:lang="{tag}" src="http://a.example/c"/>"#),
        ] {
            let data = format!(
                r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry>{content}</entry></feed>"#
            );
            let feed = parse(data.as_bytes())?;
            assert!(!feed.bozo, "{data}: {:?}", feed.bozo_exception);
            let blocks = &feed.entries[0].content;
            assert_eq!(blocks.len(), 1, "{data}");
            assert_eq!(
                blocks[0].language.as_deref(),
                kept.then_some(tag.as_str()),
                "{data}"
            );
        }
    }
    Ok(())
}
