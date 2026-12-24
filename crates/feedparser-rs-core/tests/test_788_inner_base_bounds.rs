//! The bounds on sanitizing hold for markup in which an inner `xml:base` was applied (#788).

use feedparser_rs::{Result, parse};

/// Formatting elements held open, within the bound on their weight.
const OPEN: usize = 80;

/// Blocks, each of which gets a copy of every open formatting element. The text in them pays for
/// copies with a short `href`, not with a long one.
fn blocks() -> String {
    format!("<p>{}</p>", "t ".repeat(100)).repeat(100)
}

fn long_url() -> String {
    format!("http://inner.org/{}/", "a".repeat(450))
}

fn open_elements(href: &str) -> String {
    (0..OPEN)
        .map(|id| format!("<b href={href} id={id}>"))
        .collect::<Vec<_>>()
        .concat()
}

/// The markup a sanitized value may stand for is 16 times its input.
#[track_caller]
fn assert_proportional(output: &str, input: &str) {
    assert!(
        output.len() <= 16 * input.len(),
        "{} bytes in, {} out",
        input.len(),
        output.len()
    );
}

#[test]
fn a_resolved_url_is_not_copied_past_the_markup_budget() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><content type=\"xhtml\">\
         <div xmlns=\"http://www.w3.org/1999/xhtml\"><p xml:base=\"{}\">{}{}{}</p></div>\
         </content></entry></feed>",
        long_url(),
        open_elements("\"p\""),
        blocks(),
        "</b>".repeat(OPEN),
    );
    let feed = parse(xml.as_bytes())?;
    let out = &feed.entries[0].content[0].value;
    assert!(out.contains("<b"), "not sanitized as markup");
    assert_proportional(out, &xml);
    Ok(())
}

/// The worst a base can do: close to the longest one adopted, and every byte of its path written
/// as `&amp;`. The elements are alike, so the tree builder copies three of them into each block.
#[test]
fn a_base_full_of_ampersands_is_not_copied_past_the_markup_budget() -> Result<()> {
    let xml = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><content type=\"xhtml\">\
         <div xmlns=\"http://www.w3.org/1999/xhtml\"><section xml:base=\"http://inner.org/{}/\">\
         <p>{}{}{}</p></section></div></content></entry></feed>",
        "&amp;".repeat(475),
        "<b href=\"p\" src=\"p\">".repeat(5),
        "<p>t</p>".repeat(2_000),
        "</b>".repeat(5),
    );
    let feed = parse(xml.as_bytes())?;
    let out = &feed.entries[0].content[0].value;
    assert!(out.contains("<b"), "not sanitized as markup");
    assert_proportional(out, &xml);
    Ok(())
}

/// The scanner ends `<![CDATA[` at the first `>`, html5ever in `svg` at `]]>`. Percent-encoding
/// the `]]>` of the `href` moves the end of the section into the `title`, past which its content is
/// markup.
#[test]
fn a_rewrite_that_moves_the_end_of_a_cdata_section_stays_within_the_bounds() -> Result<()> {
    // `</p>` closes the open elements, which every later block then gets a copy of.
    let payload = format!("<p>{}</p>{}", open_elements(&long_url()), blocks());
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><description><![CDATA[<svg><![CDATA[>]]>\
         <p xml:base=\"http://inner.org/\"><a href=\"]]>\">x</a>\
         <span title=\"]]>{payload}\">y</span></p></description></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    let out = feed.entries[0].summary.as_deref().unwrap_or_default();
    assert!(out.contains("title="), "the payload is no longer inert");
    assert_proportional(out, &xml);
    Ok(())
}
