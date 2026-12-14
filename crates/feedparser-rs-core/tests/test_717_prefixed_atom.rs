//! #717: Atom elements are matched by namespace and local name, whatever their prefix.

use feedparser_rs::{FeedVersion, Result, parse};

const ATOM: &str = "http://www.w3.org/2005/Atom";

#[test]
fn atom_prefixed_issue_reproducer_is_read() -> Result<()> {
    let feed = parse(
        format!(
            "<a:feed xmlns:a=\"{ATOM}\"><a:title>F</a:title><a:entry><a:title>a</a:title></a:entry></a:feed>"
        )
        .as_bytes(),
    )?;
    assert_eq!(feed.version, FeedVersion::Atom10);
    assert_eq!(feed.feed.title.as_deref(), Some("F"));
    assert_eq!(feed.entries.len(), 1);
    assert_eq!(feed.entries[0].title.as_deref(), Some("a"));
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn atom_prefixed_core_children_are_read() -> Result<()> {
    let feed = parse(
        format!(
            "<a:feed xmlns:a=\"{ATOM}\"><a:id>urn:f</a:id><a:subtitle>S</a:subtitle><a:link href=\"http://a/\"/><a:author><a:name>N</a:name></a:author><a:entry><a:id>urn:e</a:id><a:link href=\"http://a/e\"/><a:summary>sum</a:summary><a:content>body</a:content><a:updated>2024-01-02T03:04:05Z</a:updated><a:author><a:name>M</a:name></a:author><a:source><a:title>Src</a:title><a:id>urn:s</a:id></a:source></a:entry></a:feed>"
        )
        .as_bytes(),
    )?;
    assert_eq!(feed.feed.id.as_deref(), Some("urn:f"));
    assert_eq!(feed.feed.subtitle.as_deref(), Some("S"));
    assert_eq!(feed.feed.link.as_deref(), Some("http://a/"));
    assert_eq!(feed.feed.author.as_deref(), Some("N"));
    let entry = &feed.entries[0];
    assert_eq!(entry.id.as_deref(), Some("urn:e"));
    assert_eq!(entry.link.as_deref(), Some("http://a/e"));
    assert_eq!(entry.summary.as_deref(), Some("sum"));
    assert_eq!(entry.content[0].value, "body");
    assert!(entry.updated.is_some());
    assert_eq!(entry.author.as_deref(), Some("M"));
    let source = entry.source.as_ref();
    assert_eq!(source.and_then(|s| s.title.as_deref()), Some("Src"));
    assert_eq!(source.and_then(|s| s.id.as_deref()), Some("urn:s"));
    assert!(!feed.bozo, "{:?}", feed.bozo_exception);
    Ok(())
}

#[test]
fn atom_prefixed_03_root_reports_atom03() -> Result<()> {
    let feed = parse(
        b"<a:feed xmlns:a=\"http://purl.org/atom/ns#\" version=\"0.3\"><a:title>F</a:title><a:entry><a:title>a</a:title></a:entry></a:feed>",
    )?;
    assert_eq!(feed.version, FeedVersion::Atom03);
    assert_eq!(feed.feed.title.as_deref(), Some("F"));
    assert_eq!(feed.entries.len(), 1);
    Ok(())
}

#[test]
fn atom_entry_declaring_its_own_prefix_is_read() -> Result<()> {
    let feed = parse(
        format!(
            "<feed xmlns=\"{ATOM}\"><b:entry xmlns:b=\"{ATOM}\"><b:title>t</b:title></b:entry></feed>"
        )
        .as_bytes(),
    )?;
    assert_eq!(feed.entries.len(), 1);
    assert_eq!(feed.entries[0].title.as_deref(), Some("t"));
    Ok(())
}

#[test]
fn atom_foreign_namespace_title_is_not_the_entry_title() -> Result<()> {
    let feed = parse(
        format!(
            "<a:feed xmlns:a=\"{ATOM}\"><a:entry><f:title xmlns:f=\"urn:foreign\">no</f:title><a:id>1</a:id></a:entry></a:feed>"
        )
        .as_bytes(),
    )?;
    assert_eq!(feed.entries.len(), 1);
    assert_eq!(feed.entries[0].title, None);
    Ok(())
}

#[test]
fn atom_unbound_prefix_entry_is_an_entry_and_bozo() -> Result<()> {
    let feed = parse(
        format!("<feed xmlns=\"{ATOM}\"><x:entry><title>t</title></x:entry></feed>").as_bytes(),
    )?;
    assert_eq!(feed.entries.len(), 1);
    assert_eq!(feed.entries[0].title.as_deref(), Some("t"));
    assert!(feed.bozo);
    Ok(())
}

#[test]
fn atom_unbound_prefix_child_is_skipped_and_bozo() -> Result<()> {
    let feed = parse(
        format!("<feed xmlns=\"{ATOM}\"><entry><x:title>t</x:title></entry></feed>").as_bytes(),
    )?;
    assert_eq!(feed.entries[0].title, None);
    assert!(feed.bozo);
    Ok(())
}
