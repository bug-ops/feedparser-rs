//! #660: one nesting-depth rule for nested `itunes:category`, with and without `text`.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse_with_limits};

const REASON: &str = "XML nesting depth exceeds maximum";

const NESTED_WITH_TEXT: &str = r#"<itunes:category text="A"><itunes:category text="B"><itunes:category text="C"><itunes:category text="D"/></itunes:category></itunes:category></itunes:category>"#;
const TEXTLESS_EMPTY: &str = "<itunes:category><itunes:category/></itunes:category>";
const TEXTLESS_PAIRED: &str =
    "<itunes:category><itunes:category></itunes:category></itunes:category>";

fn both_formats(body: &str) -> [String; 2] {
    let ns = r#"xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd""#;
    [
        format!(r#"<rss version="2.0" {ns}><channel><title>t</title>{body}</channel></rss>"#),
        format!(r#"<feed xmlns="http://www.w3.org/2005/Atom" {ns}><title>t</title>{body}</feed>"#),
    ]
}

fn parse_at(data: &str, depth: usize) -> Result<ParsedFeed> {
    parse_with_limits(
        data.as_bytes(),
        ParserLimits::default().with_max_nesting_depth(depth),
    )
}

#[test]
fn over_deep_children_set_bozo_for_every_form() -> Result<()> {
    for body in [NESTED_WITH_TEXT, TEXTLESS_EMPTY, TEXTLESS_PAIRED] {
        // The Atom root is one level shallower than rss/channel.
        let [rss, _] = both_formats(body);
        let feed = parse_at(&rss, 3)?;
        assert!(feed.bozo, "{body}");
        assert_eq!(feed.bozo_exception.as_deref(), Some(REASON), "{body}");
    }
    Ok(())
}

#[test]
fn empty_and_paired_forms_are_judged_alike() -> Result<()> {
    for depth in [2, 3, 4, 5] {
        for (empty, paired) in both_formats(TEXTLESS_EMPTY)
            .iter()
            .zip(both_formats(TEXTLESS_PAIRED).iter())
        {
            assert_eq!(
                parse_at(empty, depth)?.bozo,
                parse_at(paired, depth)?.bozo,
                "depth {depth}: {paired}"
            );
        }
    }
    Ok(())
}

#[test]
fn data_around_an_over_deep_child_is_kept() -> Result<()> {
    let body = format!(r#"{NESTED_WITH_TEXT}<itunes:category text="After"/>"#);
    let [rss, _] = both_formats(&body);
    let feed = parse_at(&rss, 3)?;
    assert!(feed.bozo);
    let terms: Vec<&str> = feed.feed.tags.iter().map(|t| t.term.as_str()).collect();
    assert!(terms.contains(&"A"), "{terms:?}");
    assert!(terms.contains(&"After"), "{terms:?}");
    assert!(!terms.contains(&"D"), "{terms:?}");
    Ok(())
}
