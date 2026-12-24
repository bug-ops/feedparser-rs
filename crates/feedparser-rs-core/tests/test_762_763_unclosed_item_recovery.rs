//! Acceptance tests for #762 and #763: items are recovered behind unclosed elements.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

#[derive(Clone, Copy, Debug)]
enum Format {
    Rss,
    Atom,
    Rss10,
}

const FORMATS: [Format; 3] = [Format::Rss, Format::Atom, Format::Rss10];

impl Format {
    const fn item(self) -> &'static str {
        match self {
            Self::Atom => "entry",
            Self::Rss | Self::Rss10 => "item",
        }
    }

    fn document(self, items: &str) -> String {
        match self {
            Self::Rss => {
                format!("<rss version=\"2.0\"><channel><title>T</title>{items}</channel></rss>")
            }
            Self::Atom => format!(
                "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>T</title>{items}</feed>"
            ),
            Self::Rss10 => format!(
                "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
                 xmlns=\"http://purl.org/rss/1.0/\"><channel><title>T</title></channel>{items}</rdf:RDF>"
            ),
        }
    }

    fn closed_item(self, title: &str) -> String {
        let item = self.item();
        format!("<{item}><title>{title}</title></{item}>")
    }
}

/// An item holding `depth` unclosed elements, never closed itself.
fn poisoned_item(format: Format, title: &str, depth: usize) -> String {
    format!(
        "<{}><title>{title}</title>{}",
        format.item(),
        "<foo>".repeat(depth)
    )
}

fn titles(feed: &ParsedFeed) -> Vec<&str> {
    feed.entries
        .iter()
        .map(|entry| entry.title.as_deref().unwrap_or_default())
        .collect()
}

fn check_later_items_survive(depth: usize) -> Result<()> {
    for format in FORMATS {
        let items = [
            poisoned_item(format, "x", depth),
            format.closed_item("y"),
            format.closed_item("z"),
        ]
        .concat();
        let feed = parse(format.document(&items).as_bytes())?;
        assert!(feed.bozo, "{format:?} depth {depth}");
        // The item holding the deep content may itself be dropped by the depth limit.
        let found = titles(&feed);
        assert!(
            found.ends_with(&["y", "z"]),
            "{format:?} depth {depth}: {found:?}"
        );
    }
    Ok(())
}

#[test]
fn parse_recovers_items_after_one_past_the_nesting_limit() -> Result<()> {
    check_later_items_survive(150)
}

#[test]
fn parse_recovers_items_after_one_far_past_the_nesting_limit() -> Result<()> {
    check_later_items_survive(400)?;
    check_later_items_survive(5000)
}

#[test]
fn parse_recovers_items_after_several_past_the_nesting_limit() -> Result<()> {
    for format in FORMATS {
        let items = [
            poisoned_item(format, "a", 150),
            poisoned_item(format, "b", 150),
            format.closed_item("c"),
            format.closed_item("d"),
        ]
        .concat();
        let feed = parse(format.document(&items).as_bytes())?;
        let found = titles(&feed);
        assert!(found.ends_with(&["c", "d"]), "{format:?}: {found:?}");
    }
    Ok(())
}

#[test]
fn parse_keeps_items_inside_deep_closed_content_out_of_entries() -> Result<()> {
    for format in FORMATS {
        let item = format.item();
        let inner = format!(
            "{}<{item}><title>inner</title></{item}>{}",
            "<foo>".repeat(150),
            "</foo>".repeat(150)
        );
        let items = format!(
            "<{item}><title>outer</title>{inner}</{item}>{}",
            format.closed_item("next")
        );
        let feed = parse(format.document(&items).as_bytes())?;
        let found = titles(&feed);
        assert!(found.ends_with(&["next"]), "{format:?}: {found:?}");
        assert!(!found.contains(&"inner"), "{format:?}: {found:?}");
    }
    Ok(())
}

fn open_items(count: usize, unclosed: usize) -> String {
    let open = "<foo>".repeat(unclosed);
    Vec::from_fn(count, |i| format!("<item><title>t{i}</title>{open}")).concat()
}

fn check_recovered(count: usize, unclosed: usize, limits: ParserLimits) -> Result<()> {
    let input = Format::Rss.document(&open_items(count, unclosed));
    let feed = parse_with_limits(input.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), count);
    for (i, entry) in feed.entries.iter().enumerate() {
        assert_eq!(entry.title.as_deref(), Some(format!("t{i}").as_str()));
    }
    Ok(())
}

#[test]
fn parse_recovers_three_thousand_left_open_items() -> Result<()> {
    check_recovered(3000, 1, ParserLimits::default())
}

#[test]
fn parse_recovers_max_entries_left_open_items() -> Result<()> {
    check_recovered(10_000, 1, ParserLimits::default())
}

#[test]
fn parse_recovers_items_that_each_leave_several_elements_open() -> Result<()> {
    check_recovered(10_000, 5, ParserLimits::default())
}

#[test]
fn parse_recovery_bound_follows_max_entries() -> Result<()> {
    let limits = ParserLimits::default().with_max_entries(20_000);
    check_recovered(15_000, 1, limits)
}

#[test]
fn parse_still_stops_at_max_entries_left_open_items() -> Result<()> {
    let limits = ParserLimits::default().with_max_entries(100);
    let input = Format::Rss.document(&open_items(3000, 1));
    let feed = parse_with_limits(input.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), 100);
    Ok(())
}
