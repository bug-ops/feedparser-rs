//! #631: Atom feed-level `itunes:owner` / `itunes:author` promotion matches RSS 2.0.

#[expect(
    dead_code,
    reason = "shared test helpers; this test binary uses a subset"
)]
mod common;

use common::{atom, rss};
use feedparser_rs::Result;

const FRAGMENT: &str = "<title>t</title><itunes:author>IA</itunes:author><itunes:owner><itunes:name>Own</itunes:name><itunes:email>o@example.com</itunes:email></itunes:owner>";

#[test]
fn atom_owner_name_wins_over_itunes_author() -> Result<()> {
    let feed = atom(FRAGMENT)?;
    assert!(!feed.bozo);
    assert_eq!(feed.feed.author.as_deref(), Some("Own"));
    let detail = feed.feed.author_detail.as_ref();
    assert_eq!(
        detail.and_then(|p| p.name.as_deref()),
        Some("Own"),
        "author_detail: {detail:?}"
    );
    assert_eq!(
        detail.and_then(|p| p.email.as_ref()).map(|e| &**e),
        Some("o@example.com")
    );
    assert!(feed.feed.publisher_detail.is_some());
    Ok(())
}

#[test]
fn atom_promotion_equals_rss_promotion() -> Result<()> {
    let from_atom = atom(FRAGMENT)?;
    let from_rss = rss(FRAGMENT)?;
    assert_eq!(from_atom.feed.author, from_rss.feed.author);
    assert_eq!(
        format!("{:?}", from_atom.feed.author_detail),
        format!("{:?}", from_rss.feed.author_detail)
    );
    assert_eq!(from_atom.feed.publisher, from_rss.feed.publisher);
    assert_eq!(
        format!("{:?}", from_atom.feed.publisher_detail),
        format!("{:?}", from_rss.feed.publisher_detail)
    );
    Ok(())
}

#[test]
fn atom_itunes_author_fills_author_without_owner() -> Result<()> {
    let feed = atom("<title>t</title><itunes:author>IA</itunes:author>")?;
    assert_eq!(feed.feed.author.as_deref(), Some("IA"));
    Ok(())
}

#[test]
fn atom_own_author_is_not_replaced_by_owner() -> Result<()> {
    let feed = atom(
        "<title>t</title><author><name>Mine</name></author><itunes:owner><itunes:name>Own</itunes:name></itunes:owner>",
    )?;
    assert_eq!(feed.feed.author.as_deref(), Some("Mine"));
    Ok(())
}
