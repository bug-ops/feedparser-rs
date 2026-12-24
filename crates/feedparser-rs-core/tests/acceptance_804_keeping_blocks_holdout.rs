//! Holdout tests for #804.

use feedparser_rs::util::sanitize::{sanitize_feed, sanitize_feed_keeping_blocks};
use feedparser_rs::{ParseOptions, ParsedFeed, ParserLimits, Result, parse_with_options};

const XML: &str = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title type=\"text\">&lt;nav&gt;</title>\
    <entry><title type=\"html\">&lt;NAV&gt;a&lt;/NAV&gt;</title>\
    <summary type=\"text\">&lt;section onclick=x&gt;</summary>\
    <content type=\"html\">&lt;aside&gt;&lt;a href=\"p\"&gt;l&lt;/a&gt;&lt;/aside&gt;</content>\
    </entry></feed>";

fn raw() -> Result<ParsedFeed> {
    parse_with_options(
        XML.as_bytes(),
        &ParseOptions::default().with_sanitize_html(false),
    )
}

#[test]
fn sanitize_feed_keeping_blocks_has_the_plain_text_exemptions_of_sanitize_feed() -> Result<()> {
    let mut feed = raw()?;
    sanitize_feed_keeping_blocks(&mut feed, &ParserLimits::default());
    assert_eq!(feed.feed.title.as_deref(), Some("<nav>"));
    let entry = &feed.entries[0];
    assert_eq!(entry.title.as_deref(), Some("<nav>a</nav>"));
    assert_eq!(entry.summary.as_deref(), Some("<section onclick=x>"));
    assert_eq!(
        entry.content[0].value,
        "<aside><a href=\"p\" rel=\"nofollow noopener noreferrer\">l</a></aside>"
    );
    Ok(())
}

#[test]
fn sanitize_feed_keeping_blocks_keeps_sanitized_input_safe() -> Result<()> {
    let mut feed = raw()?;
    sanitize_feed(&mut feed, &ParserLimits::default());
    let once = feed.entries[0].content[0].value.clone();
    sanitize_feed_keeping_blocks(&mut feed, &ParserLimits::default());
    assert_eq!(feed.entries[0].content[0].value, once);
    Ok(())
}
