//! #686: items that each leave an element open are recovered past the nesting limit.

use feedparser_rs::{ParsedFeed, ParserLimits, Result, parse, parse_with_limits};

fn open_items(count: usize, item: &str) -> String {
    Vec::from_fn(count, |i| format!("<{item}><title>t{i}</title><foo>")).concat()
}

fn rss(count: usize) -> String {
    format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>T</title>{}",
        open_items(count, "item")
    )
}

fn assert_recovered(feed: &ParsedFeed, count: usize) {
    assert!(feed.bozo);
    assert_eq!(feed.entries.len(), count);
    for (i, entry) in feed.entries.iter().enumerate() {
        assert_eq!(entry.title.as_deref(), Some(format!("t{i}").as_str()));
    }
}

#[test]
fn rss_items_past_the_nesting_limit_are_recovered() -> Result<()> {
    let feed = parse(format!("{}</channel></rss>", rss(99)).as_bytes())?;
    assert_recovered(&feed, 99);
    Ok(())
}

#[test]
fn truncated_rss_items_past_the_nesting_limit_are_recovered() -> Result<()> {
    assert_recovered(&parse(rss(99).as_bytes())?, 99);
    Ok(())
}

#[test]
fn atom_entries_past_the_nesting_limit_are_recovered() -> Result<()> {
    let input = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>T</title>{}</feed>",
        open_items(150, "entry")
    );
    assert_recovered(&parse(input.as_bytes())?, 150);
    Ok(())
}

#[test]
fn rss10_items_past_the_nesting_limit_are_recovered() -> Result<()> {
    let input = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns=\"http://purl.org/rss/1.0/\"><channel><title>T</title></channel>{}</rdf:RDF>",
        open_items(150, "item")
    );
    assert_recovered(&parse(input.as_bytes())?, 150);
    Ok(())
}

fn closed_item(title: usize) -> String {
    format!("<item><title>t{title}</title></item>")
}

#[test]
fn a_closed_item_past_the_nesting_limit_loses_no_earlier_item() -> Result<()> {
    let input = format!("{}{}</channel></rss>", rss(80), closed_item(80));
    assert_recovered(&parse(input.as_bytes())?, 81);
    Ok(())
}

#[test]
fn a_closed_item_past_a_small_nesting_limit_loses_no_earlier_item() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(10);
    let input = format!("{}{}</channel></rss>", rss(19), closed_item(19));
    assert_recovered(&parse_with_limits(input.as_bytes(), limits)?, 20);
    Ok(())
}

#[test]
fn closed_items_between_open_ones_past_the_nesting_limit_are_recovered() -> Result<()> {
    let open = |from: usize, count: usize| -> String {
        Vec::from_fn(count, |i| {
            format!("<item><title>t{}</title><foo>", from + i)
        })
        .concat()
    };
    // The second closed item leaves a child open.
    let input = format!(
        "<rss version=\"2.0\"><channel>{}{}{}<item><title>t81</title><bar></item>{}</channel></rss>",
        open(0, 60),
        closed_item(60),
        open(61, 20),
        open(82, 10),
    );
    assert_recovered(&parse(input.as_bytes())?, 92);
    Ok(())
}

#[test]
fn well_formed_same_named_elements_past_the_nesting_limit_are_not_mismatched() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(5);
    let input = format!(
        "<rss version=\"2.0\"><channel><item>{}{}</item></channel></rss>",
        "<div>".repeat(8),
        "</div>".repeat(8)
    );
    let feed = parse_with_limits(input.as_bytes(), limits)?;
    assert!(
        feed.bozo_exception
            .as_deref()
            .is_some_and(|reason| reason.contains("depth")),
        "{:?}",
        feed.bozo_exception
    );
    Ok(())
}

#[test]
fn nesting_limit_still_bounds_elements_that_no_item_closes() -> Result<()> {
    let limits = ParserLimits::default().with_max_nesting_depth(10);
    let input = format!(
        "<rss version=\"2.0\"><channel><item><title>x</title>{}<b>deep</b></channel></rss>",
        "<foo>".repeat(1_000)
    );
    let feed = parse_with_limits(input.as_bytes(), limits)?;
    assert!(feed.bozo);
    assert!(feed.entries.len() <= 1);
    Ok(())
}
