//! Sanitizing time must stay linear in the number of attributes on tags, whether they sit on
//! one tag, on formatting elements left open, or on repeated `<html>` tags.

#[path = "common/linear.rs"]
mod linear;

use std::fmt::Write;
use std::time::Duration;

use feedparser_rs::parse;
use feedparser_rs::util::sanitize::{sanitize_html, strip_tags};
use linear::{Growth, assert_linear};

const GROWTH: Growth = Growth {
    scale: 8,
    max_ratio: 20,
    noise_floor: Duration::from_millis(400),
};

/// `count` distinct attributes, each written by `form` and preceded by a space.
fn attributes(count: usize, form: fn(usize) -> String) -> String {
    Vec::from_fn(count, |i| format!(" {}", form(i))).concat()
}

fn empty_value(i: usize) -> String {
    format!("a{i}=\"\"")
}

fn summary_of(document: &str) -> String {
    parse(document.as_bytes())
        .ok()
        .and_then(|feed| {
            let entry = feed.entries.into_iter().next()?;
            entry
                .content
                .into_iter()
                .next()
                .map(|content| content.value)
                .or(entry.summary)
        })
        .unwrap_or_default()
}

fn rss(description: &str) -> String {
    format!(
        "<rss version=\"2.0\"><channel><item><description>{description}</description></item></channel></rss>"
    )
}

fn rss_cdata(html: &str) -> String {
    rss(&format!("<![CDATA[{html}]]>"))
}

fn atom_xhtml(markup: &str) -> String {
    format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><content type=\"xhtml\">\
         <div xmlns=\"http://www.w3.org/1999/xhtml\">{markup}</div></content></entry></feed>"
    )
}

#[test]
fn a_tag_keeps_its_markup_up_to_the_attribute_bound() {
    let at_bound = format!("<p{}>x</p>", attributes(1024, empty_value));
    assert_eq!(sanitize_html(&at_bound), "<p>x</p>");
    let past_bound = format!("<p{}>x</p>", attributes(1025, empty_value));
    assert!(sanitize_html(&past_bound).starts_with("&lt;p a0="));
    assert!(!strip_tags(&past_bound).contains('<'));
}

#[test]
fn every_attribute_syntax_counts_towards_the_bound() {
    let many = |form| attributes(1100, form);
    let shapes = [
        format!("<p{}>x</p>", many(|i| format!("a{i}"))),
        format!("<p{}>x</p>", many(|i| format!("a{i}=1"))),
        format!("<p{}>x</p>", many(|i| format!("a{i}='>'"))),
        format!("<p{}>x</p>", many(|i| format!("a{i}=\">\""))),
        format!("<p{}>x</p>", many(empty_value).replace(' ', "/")),
        format!(
            "<p a{}>x</p>",
            many(|i| format!("a{i}=''")).replace(' ', "")
        ),
        format!("<p>x</p{}>", many(empty_value)),
        format!("<p{}", many(empty_value)),
        format!("<textarea></textarea{}>", many(empty_value)),
        format!("<svg{}></svg>", many(empty_value)),
        format!("<p\r\n{}>x</p>", many(empty_value).replace(' ', "\x0c")),
    ];
    for shape in shapes {
        let head: String = shape.chars().take(40).collect();
        assert!(sanitize_html(&shape).contains("&lt;"), "{head:?}");
    }
}

#[test]
fn the_attribute_bound_applies_to_every_form_of_item_markup() {
    let element = format!("<p{}>x</p>", attributes(1025, empty_value));
    for document in [rss_cdata(&element), rss(&element), atom_xhtml(&element)] {
        let summary = summary_of(&document);
        assert!(summary.contains("&lt;p a0="), "{summary:.60}");
    }
}

/// Every word after a `<` in a script counts as an attribute, up to the next `>`.
#[test]
fn a_script_with_a_comparison_does_not_escape_the_markup_around_it() {
    let statements = "  var item = list[i], label = item.name + ' ' + item.value;\n\
                        if (item.visible === true) { total = total + item.value; }\n\
                        else { hidden = hidden + 1; }\n";
    let html = format!(
        "<p>Hello <b>reader</b></p><script>\nfor (var i=0; i<list.length; i++) {{\n{}}}\n\
         </script><p>Bye</p>",
        statements.repeat(15)
    );
    let kept = "<p>Hello <b>reader</b></p><p>Bye</p>";
    assert_eq!(sanitize_html(&html), kept);
    assert_eq!(summary_of(&rss_cdata(&html)), kept);
}

#[test]
fn ordinary_markup_with_several_attributes_is_kept() {
    let link = "<p><a href=\"/x\" title=\"t\" target=\"_blank\" class=\"c\" id=\"i\">link</a></p>";
    let font = "<p><font face=\"Arial\" size=\"2\" color=\"#000\"><b class=\"c\">x</p>";
    for unit in [link, font] {
        let out = sanitize_html(&format!("{}a &amp; b", unit.repeat(300)));
        assert!(out.starts_with("<p>"), "{out:.80}");
    }
}

fn through_parse(html: &str) {
    assert!(parse(rss_cdata(html).as_bytes()).is_ok_and(|feed| feed.entries.len() == 1));
}

#[test]
fn attributes_on_one_tag_are_linear() {
    let build = |n| format!("<p{}>x</p>", attributes(n, empty_value));
    assert_linear(&GROWTH, build, 4_000, through_parse);
}

/// `open` formatting elements left open with 64 attributes each, then `tail`.
fn open_heavy_elements(open: usize, tail: &str) -> String {
    let shared = attributes(63, empty_value);
    let mut html = String::new();
    for i in 0..open {
        assert!(write!(html, "<b id={i}{shared}>").is_ok());
    }
    html + tail
}

#[test]
fn attributes_on_open_formatting_elements_count_towards_their_bound() {
    let pairs = "<b></b>".repeat(10);
    for tail in [pairs.clone(), format!("{pairs}&amp;")] {
        let over = open_heavy_elements(4, &tail);
        assert!(!sanitize_html(&over).contains('<'), "{tail:.20}");
        assert!(!summary_of(&rss_cdata(&over)).contains('<'));
        assert!(sanitize_html(&open_heavy_elements(3, &tail)).starts_with("<b id=\"0\">"));
    }
}

#[test]
fn long_attribute_names_count_towards_the_formatting_bound() {
    let document = |name_length: usize| {
        let prefix = "x".repeat(name_length);
        let names = Vec::from_fn(250, |i| format!(" {prefix}{i:03}")).concat();
        format!("<p>Hello</p><b{names}>{}", "<b></b>".repeat(10))
    };
    let over = document(600);
    assert!(!sanitize_html(&over).contains('<'));
    assert!(!summary_of(&rss_cdata(&over)).contains('<'));
    assert!(sanitize_html(&document(30)).starts_with("<p>Hello</p><b><b></b>"));
}

/// `count` `<html>` start tags, each adding one attribute to the root element.
fn root_tags(count: usize) -> String {
    (0..count).fold(String::new(), |mut html, i| {
        assert!(write!(html, "<html a{i}=\"\"/>").is_ok());
        html
    })
}

#[test]
fn repeated_root_tags_are_bounded() {
    let kept = format!("{}<p>x</p>", root_tags(16));
    assert_eq!(sanitize_html(&kept), "<p>x</p>");
    let over = format!("{}<p>x</p>", root_tags(17));
    assert!(sanitize_html(&over).starts_with("&lt;html a0="));
    assert!(summary_of(&rss_cdata(&over)).starts_with("&lt;html a0="));
}

#[test]
fn attributes_on_repeated_root_tags_are_linear() {
    assert_linear(&GROWTH, root_tags, 1_200, through_parse);
}
