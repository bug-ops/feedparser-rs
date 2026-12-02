//! #622: `podcast:funding` messages and `podcast:soundbite` titles keep text after child elements.

use feedparser_rs::{FeedError, ParsedFeed, Result, parse};

fn podcast_feed(body: &str) -> Result<ParsedFeed> {
    parse(
        format!(
            r#"<rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel>{body}</channel></rss>"#
        )
        .as_bytes(),
    )
}

#[test]
fn funding_message_keeps_text_after_inline_markup() -> Result<()> {
    let feed =
        podcast_feed(r#"<podcast:funding url="http://f">Support <b>us</b> now</podcast:funding>"#)?;
    assert!(!feed.bozo);
    let funding = feed
        .feed
        .podcast
        .as_ref()
        .and_then(|p| p.funding.first())
        .ok_or_else(|| FeedError::Unknown("funding missing".into()))?;
    assert_eq!(funding.message.as_deref(), Some("Support us now"));
    Ok(())
}

#[test]
fn soundbite_title_keeps_text_after_inline_markup() -> Result<()> {
    let feed = podcast_feed(
        r#"<item><podcast:soundbite startTime="1" duration="2">Great <i>quote</i> here</podcast:soundbite></item>"#,
    )?;
    assert!(!feed.bozo);
    let soundbite = feed
        .entries
        .first()
        .and_then(|e| e.podcast.as_ref())
        .and_then(|p| p.soundbite.first())
        .ok_or_else(|| FeedError::Unknown("soundbite missing".into()))?;
    assert_eq!(soundbite.title.as_deref(), Some("Great quote here"));
    Ok(())
}
