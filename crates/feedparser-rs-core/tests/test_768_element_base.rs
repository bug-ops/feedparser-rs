//! `xml:base` on the elements below a feed, channel, item or entry (#768).

use feedparser_rs::{Result, parse};

const LINK: &str = "&lt;a href=\"p\"&gt;x&lt;/a&gt;";

#[track_caller]
fn assert_links_to(value: Option<&str>, url: &str) {
    let value = value.unwrap_or_default();
    assert!(value.contains(&format!("href=\"{url}\"")), "{value}");
}

fn rss2(channel: &str) -> String {
    format!(
        "<rss version=\"2.0\" xml:base=\"http://root.org/\" \
         xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <channel>{channel}</channel></rss>"
    )
}

fn rdf(body: &str) -> String {
    format!(
        "<rdf:RDF xmlns=\"http://purl.org/rss/1.0/\" xml:base=\"http://root.org/\" \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{body}</rdf:RDF>"
    )
}

fn atom(base: &str, body: &str) -> String {
    format!("<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:base=\"{base}\">{body}</feed>")
}

#[test]
fn rss10_channel_base_applies_to_channel_texts() -> Result<()> {
    let xml = rdf(&format!(
        "<channel xml:base=\"http://chan.org/x/\"><title>{LINK}</title>\
         <dc:description>{LINK}</dc:description></channel>"
    ));
    let feed = parse(xml.as_bytes())?.feed;
    assert_links_to(feed.title.as_deref(), "http://chan.org/x/p");
    assert_links_to(feed.subtitle.as_deref(), "http://chan.org/x/p");
    Ok(())
}

#[test]
fn rss20_item_text_bases_apply() -> Result<()> {
    let xml = rss2(&format!(
        "<item><description xml:base=\"http://d.org/\">{LINK}</description></item>\
         <item><content:encoded xml:base=\"http://c.org/\">{LINK}</content:encoded></item>"
    ));
    let feed = parse(xml.as_bytes())?;
    assert_links_to(feed.entries[0].summary.as_deref(), "http://d.org/p");
    let content = &feed.entries[1].content[0];
    assert_links_to(Some(&content.value), "http://c.org/p");
    assert_eq!(content.base.as_deref(), Some("http://c.org/"));
    Ok(())
}

#[test]
fn atom_id_and_author_bases_apply() -> Result<()> {
    let xml = atom(
        "http://root.org/a/",
        "<entry><id xml:base=\"http://i.org/\">1</id>\
         <author xml:base=\"http://au.org/\"><name>n</name><uri>me</uri></author></entry>",
    );
    let feed = parse(xml.as_bytes())?;
    let entry = &feed.entries[0];
    assert_eq!(entry.id.as_deref(), Some("http://i.org/1"));
    let author = entry.author_detail.as_ref();
    assert_eq!(
        author.and_then(|a| a.uri.as_deref()),
        Some("http://au.org/me")
    );
    Ok(())
}

#[test]
fn atom_relative_bases_apply_once_per_level() -> Result<()> {
    let xml = atom(
        "http://root.org/",
        &format!(
            "<title xml:base=\"f/\" type=\"html\">{LINK}</title>\
             <entry xml:base=\"e/\">\
             <title xml:base=\"t/\" type=\"html\">{LINK}</title>\
             <summary xml:base=\"s/\" type=\"html\">{LINK}</summary>\
             <content xml:base=\"c/\" type=\"html\">{LINK}</content>\
             <content xml:base=\"o/\" src=\"v\"/>\
             <source xml:base=\"src/\"><id>1</id></source>\
             <link xml:base=\"l/\" href=\"p\"/></entry>"
        ),
    );
    let feed = parse(xml.as_bytes())?;
    assert_links_to(feed.feed.title.as_deref(), "http://root.org/f/p");
    let entry = &feed.entries[0];
    assert_links_to(entry.title.as_deref(), "http://root.org/e/t/p");
    assert_links_to(entry.summary.as_deref(), "http://root.org/e/s/p");
    assert_links_to(Some(&entry.content[0].value), "http://root.org/e/c/p");
    assert_eq!(
        entry.content[1].base.as_deref(),
        Some("http://root.org/e/o/")
    );
    let source = entry.source.as_ref();
    assert_eq!(
        source.and_then(|s| s.id.as_deref()),
        Some("http://root.org/e/src/1")
    );
    assert_eq!(entry.link.as_deref(), Some("http://root.org/e/l/p"));
    Ok(())
}

#[test]
fn rss20_relative_bases_apply_once_per_level() -> Result<()> {
    let xml = rss2(&format!(
        "<title xml:base=\"t/\">{LINK}</title>\
         <image xml:base=\"img/\"><url>a.png</url></image>\
         <item xml:base=\"i/\"><description xml:base=\"d/\">{LINK}</description>\
         <comments xml:base=\"m/\">c</comments><comments>c</comments></item>"
    ));
    let feed = parse(xml.as_bytes())?;
    assert_links_to(feed.feed.title.as_deref(), "http://root.org/t/p");
    let image = feed.feed.image.as_ref();
    assert_eq!(
        image.map(|i| i.url.as_str()),
        Some("http://root.org/img/a.png")
    );
    let entry = &feed.entries[0];
    assert_links_to(entry.summary.as_deref(), "http://root.org/i/d/p");
    assert_eq!(entry.comments.as_deref(), Some("http://root.org/i/c"));
    Ok(())
}

#[test]
fn rss10_relative_bases_apply_once_per_level() -> Result<()> {
    let xml = rdf(&format!(
        "<channel xml:base=\"c/\"><title xml:base=\"t/\">{LINK}</title></channel>\
         <image xml:base=\"img/\"><url>a.png</url></image>\
         <item xml:base=\"i/\"><title xml:base=\"t/\">{LINK}</title>\
         <description>{LINK}</description></item>"
    ));
    let feed = parse(xml.as_bytes())?;
    assert_links_to(feed.feed.title.as_deref(), "http://root.org/c/t/p");
    let image = feed.feed.image.as_ref();
    assert_eq!(
        image.map(|i| i.url.as_str()),
        Some("http://root.org/img/a.png")
    );
    let entry = &feed.entries[0];
    assert_links_to(entry.title.as_deref(), "http://root.org/i/t/p");
    assert_links_to(entry.summary.as_deref(), "http://root.org/i/p");
    Ok(())
}

#[test]
fn channel_link_with_its_own_base_is_still_the_base_of_the_feed() -> Result<()> {
    let xml = "<rss version=\"2.0\"><channel>\
               <link xml:base=\"http://z.org/\">http://h.org/</link>\
               <item><link>a</link></item></channel></rss>";
    let feed = parse(xml.as_bytes())?;
    assert_eq!(feed.entries[0].link.as_deref(), Some("http://h.org/a"));
    Ok(())
}

#[test]
fn each_value_of_a_feed_resolves_against_its_own_base() -> Result<()> {
    let xml = rss2(&format!(
        "<item><description xml:base=\"http://one.org/\">{LINK}</description></item>\
         <item><description xml:base=\"http://two.org/\">{LINK}</description></item>\
         <item><description>{LINK}</description></item>"
    ));
    let feed = parse(xml.as_bytes())?;
    let summary = |i: usize| feed.entries[i].summary.as_deref();
    assert_links_to(summary(0), "http://one.org/p");
    assert_links_to(summary(1), "http://two.org/p");
    assert_links_to(summary(2), "http://root.org/p");
    Ok(())
}

#[test]
fn bases_on_the_children_of_source_and_person_elements_apply() -> Result<()> {
    let xml = atom(
        "http://root.org/",
        "<author xml:base=\"a/\"><name>n</name><uri xml:base=\"u/\">me</uri></author>\
         <entry><contributor><name>m</name><uri xml:base=\"http://c.org/\">me</uri></contributor>\
         <source><id xml:base=\"http://i.org/\">1</id><link xml:base=\"l/\" href=\"p\"/>\
         </source></entry>",
    );
    let feed = parse(xml.as_bytes())?;
    let author = feed.feed.author_detail.as_ref();
    assert_eq!(
        author.and_then(|a| a.uri.as_deref()),
        Some("http://root.org/a/u/me")
    );
    let entry = &feed.entries[0];
    assert_eq!(
        entry.contributors[0].uri.as_deref(),
        Some("http://c.org/me")
    );
    let source = entry.source.as_ref();
    assert_eq!(source.and_then(|s| s.id.as_deref()), Some("http://i.org/1"));
    assert_eq!(
        source.and_then(|s| s.link.as_deref()),
        Some("http://root.org/l/p")
    );
    assert_eq!(
        source.map(|s| s.links[0].href.as_str()),
        Some("http://root.org/l/p")
    );
    Ok(())
}

#[test]
fn bases_on_the_children_of_rss20_image_and_textinput_apply() -> Result<()> {
    let xml = rss2(
        "<image xml:base=\"a/\"><url xml:base=\"b/\">c.png</url>\
         <link xml:base=\"http://l.org/\">h</link></image>\
         <textInput><link xml:base=\"t/\">q</link></textInput>",
    );
    let feed = parse(xml.as_bytes())?.feed;
    let image = feed.image.as_ref();
    assert_eq!(
        image.map(|i| i.url.as_str()),
        Some("http://root.org/a/b/c.png")
    );
    assert_eq!(
        image.and_then(|i| i.link.as_deref()),
        Some("http://l.org/h")
    );
    let textinput = feed.textinput.as_ref();
    assert_eq!(
        textinput.and_then(|t| t.link.as_deref()),
        Some("http://root.org/t/q")
    );
    Ok(())
}

#[test]
fn bases_on_the_children_of_an_rss10_image_apply() -> Result<()> {
    let xml = rdf("<channel/><image><url xml:base=\"img/\">a.png</url>\
         <link xml:base=\"http://l.org/\">h</link></image>");
    let feed = parse(xml.as_bytes())?.feed;
    let image = feed.image.as_ref();
    assert_eq!(
        image.map(|i| i.url.as_str()),
        Some("http://root.org/img/a.png")
    );
    assert_eq!(
        image.and_then(|i| i.link.as_deref()),
        Some("http://l.org/h")
    );
    Ok(())
}
