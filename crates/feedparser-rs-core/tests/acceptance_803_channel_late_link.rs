//! Acceptance tests for #803: channel URL fields resolve the same whether they precede or
//! follow the channel `<link>`.

use feedparser_rs::{ParseOptions, ParsedFeed, Result, parse, parse_with_options};

const LINK: &str = "<link>http://l.org/</link>";

fn rss(channel: &str) -> String {
    format!(
        "<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\
         <channel>{channel}</channel></rss>"
    )
}

/// Every channel URL field, without the channel link itself.
fn url_fields(feed: &ParsedFeed) -> Vec<Option<String>> {
    let meta = &feed.feed;
    let owned = |url: Option<&str>| url.map(str::to_string);
    let mut fields = vec![
        owned(meta.docs.as_deref()),
        owned(meta.image.as_ref().map(|i| i.url.as_str())),
        owned(meta.image.as_ref().and_then(|i| i.link.as_deref())),
        owned(meta.textinput.as_ref().and_then(|t| t.link.as_deref())),
        owned(meta.next_url.as_deref()),
        owned(meta.id.as_deref()),
        owned(meta.author_detail.as_ref().and_then(|a| a.uri.as_deref())),
    ];
    let mut links: Vec<_> = meta.links.iter().map(|l| l.href.to_string()).collect();
    links.sort();
    fields.extend(links.into_iter().map(Some));
    fields
}

/// Asserts that `fields` before the link give the URL fields that they give after it.
fn assert_order_free(fields: &str) -> Result<()> {
    let before = parse(rss(&format!("{fields}{LINK}")).as_bytes())?;
    let after = parse(rss(&format!("{LINK}{fields}")).as_bytes())?;
    assert_eq!(url_fields(&before), url_fields(&after), "{fields}");
    Ok(())
}

#[test]
fn parse_resolves_the_fields_of_the_issue_against_a_late_channel_link() -> Result<()> {
    let feed = parse(
        rss(&format!(
            "<docs>d</docs><image><url>i.png</url><link>il</link></image>\
             <textInput><title>t</title><link>tl</link></textInput>{LINK}"
        ))
        .as_bytes(),
    )?;
    let meta = &feed.feed;
    assert_eq!(meta.docs.as_deref(), Some("http://l.org/d"));
    let image = meta.image.as_ref();
    assert_eq!(image.map(|i| i.url.as_str()), Some("http://l.org/i.png"));
    assert_eq!(
        image.and_then(|i| i.link.as_deref()),
        Some("http://l.org/il")
    );
    assert_eq!(
        meta.textinput.as_ref().and_then(|t| t.link.as_deref()),
        Some("http://l.org/tl")
    );
    Ok(())
}

/// Each field alone must be enough to have it resolved.
#[test]
fn parse_resolves_each_channel_url_field_that_alone_precedes_the_link() -> Result<()> {
    for field in [
        "<docs>d</docs>",
        "<image><url>i.png</url></image>",
        "<image><url>http://e.com/i.png</url><link>il</link></image>",
        "<textInput><title>t</title><link>tl</link></textInput>",
        "<atom:link rel=\"self\" href=\"self.xml\"/>",
        "<atom:link rel=\"next\" href=\"page2.xml\"/>",
        "<atom:id>urn</atom:id>",
        "<atom:id>feed/1</atom:id>",
        "<atom:author><atom:name>n</atom:name><atom:uri>me</atom:uri></atom:author>",
    ] {
        assert_order_free(field)?;
    }
    Ok(())
}

#[test]
fn parse_resolves_a_late_base_under_a_relative_xml_base_on_the_image() -> Result<()> {
    let image = "<image xml:base=\"img/\"><url>i.png</url><link>il</link></image>";
    let feed = parse(rss(&format!("{image}{LINK}")).as_bytes())?;
    let found = feed.feed.image.as_ref();
    assert_eq!(
        found.map(|i| i.url.as_str()),
        Some("http://l.org/img/i.png")
    );
    assert_order_free(image)
}

#[test]
fn parse_leaves_early_channel_urls_relative_when_resolution_is_off() -> Result<()> {
    // Regression guard.
    let options = ParseOptions::default().with_resolve_relative_uris(false);
    let feed = parse_with_options(rss(&format!("<docs>d</docs>{LINK}")).as_bytes(), &options)?;
    assert_eq!(feed.feed.docs.as_deref(), Some("d"));
    Ok(())
}
