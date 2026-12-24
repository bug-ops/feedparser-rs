//! Acceptance tests for #804: `sanitize_feed_keeping_blocks` is `sanitize_feed` that leaves the
//! block elements in place.

#[path = "common/linear.rs"]
mod linear;

use std::time::Duration;

use feedparser_rs::util::sanitize::{
    UNWRAPPED_BLOCKS, sanitize_feed, sanitize_feed_keeping_blocks, sanitize_html,
};
use feedparser_rs::{ParseOptions, ParsedFeed, ParserLimits, parse_with_options};
use linear::{Growth, assert_linear};
use proptest::prelude::*;

const NAMES: [&str; 21] = [
    "address",
    "article",
    "aside",
    "center",
    "details",
    "dialog",
    "dir",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "header",
    "hgroup",
    "legend",
    "main",
    "menu",
    "nav",
    "search",
    "section",
    "summary",
];

/// A feed parsed without sanitizing, whose one item holds `html` as title, description and
/// content.
fn raw(html: &str) -> ParsedFeed {
    let xml = format!(
        "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\
         <channel><item><title><![CDATA[{html}]]></title>\
         <description><![CDATA[{html}]]></description>\
         <content:encoded><![CDATA[{html}]]></content:encoded></item></channel></rss>"
    );
    let options = ParseOptions::default().with_sanitize_html(false);
    parse_with_options(xml.as_bytes(), &options).unwrap_or_default()
}

/// Title, summary, summary detail and content of the one item.
fn values(feed: &ParsedFeed) -> Vec<String> {
    let Some(entry) = feed.entries.first() else {
        return Vec::new();
    };
    [
        entry.title.clone(),
        entry.summary.clone(),
        entry.summary_detail.as_ref().map(|d| d.value.clone()),
        entry.content.first().map(|c| c.value.clone()),
    ]
    .into_iter()
    .map(Option::unwrap_or_default)
    .collect()
}

fn keeping(html: &str) -> Vec<String> {
    let mut feed = raw(html);
    sanitize_feed_keeping_blocks(&mut feed, &ParserLimits::default());
    values(&feed)
}

fn dropping(html: &str) -> Vec<String> {
    let mut feed = raw(html);
    sanitize_feed(&mut feed, &ParserLimits::default());
    values(&feed)
}

/// `html` without the start and end tags of the block elements.
fn without_block_tags(html: &str) -> String {
    let mut pieces = html.split('<');
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let (tag, text) = piece.split_once('>').unwrap_or((piece, ""));
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if !NAMES.contains(&name.as_str()) {
            out.extend(["<", tag, ">"]);
        }
        out.push_str(text);
    }
    out
}

#[test]
fn unwrapped_blocks_lists_the_block_elements_that_sanitize_html_removes() {
    let mut found = UNWRAPPED_BLOCKS.to_vec();
    found.sort_unstable();
    assert_eq!(found, NAMES);
    for name in UNWRAPPED_BLOCKS {
        assert_eq!(sanitize_html(&format!("<{name}>a</{name}>")), "a", "{name}");
    }
}

#[test]
fn sanitize_feed_keeping_blocks_keeps_every_block_element_in_every_value() {
    for name in NAMES {
        let html = format!("<{name}>a</{name}><{name}>b</{name}>");
        for value in keeping(&html) {
            assert_eq!(value, html, "{name}");
        }
    }
}

#[test]
fn sanitize_feed_keeping_blocks_keeps_only_allowed_attributes_and_no_script() {
    let html = "<form action=\"http://e.com/x\" onsubmit=\"a()\" class=\"c\">\
        <section style=\"x\" onclick=\"a()\" id=\"i\">t<script>a()</script><style>b{}</style>\
        <a href=\"javascript:a()\">l</a></section></form>";
    for value in keeping(html) {
        for kept in ["<form class=\"c\">", "<section id=\"i\">"] {
            assert!(value.contains(kept), "{value}");
        }
        for gone in [
            "action", "onsubmit", "onclick", "style", "script", "a()", "b{}",
        ] {
            assert!(!value.contains(gone), "{gone}: {value}");
        }
    }
}

#[test]
fn sanitize_feed_keeping_blocks_leaves_relative_urls_as_written() {
    for value in keeping("<nav><a href=\"p\">l</a><img src=\"i.png\"></nav>") {
        assert!(value.contains("href=\"p\""), "{value}");
        assert!(value.contains("src=\"i.png\""), "{value}");
    }
}

#[test]
fn sanitize_feed_keeping_blocks_closes_blocks_that_have_no_end_tag() {
    // Content is always markup; unclosed tags in a title or description may be plain text.
    assert_eq!(
        keeping("<section>a<section>b")[3],
        "<section>a<section>b</section></section>"
    );
}

const FRAGMENTS: &[&str] = &[
    "a",
    " ",
    "&amp;",
    "<p>",
    "</p>",
    "<div>",
    "</div>",
    "<b>",
    "</b>",
    "<table>",
    "<tr>",
    "<td>",
    "</table>",
    "<svg>",
    "</svg>",
    "<math>",
    "<style>",
    "</style>",
    "<plaintext>",
    "<button>",
    "<!-- c -->",
    "<br>",
];

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        proptest::sample::select(FRAGMENTS).prop_map(str::to_string),
        proptest::sample::select(&NAMES[..]).prop_map(|n| format!("<{n}>")),
        proptest::sample::select(&NAMES[..]).prop_map(|n| format!("</{n}>")),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn sanitize_feed_keeping_blocks_differs_from_sanitize_feed_by_the_block_tags_only(
        pieces in proptest::collection::vec(piece(), 0..24)
    ) {
        let html = pieces.concat();
        // Content only: the other values may be plain text, whose tags are not markup.
        let kept = without_block_tags(&keeping(&html)[3]);
        prop_assert_eq!(&kept, &dropping(&html)[3], "{}", html);
    }
}

fn through_keeping(html: &str) {
    std::hint::black_box(keeping(html));
}

#[test]
fn sanitize_feed_keeping_blocks_is_linear() {
    let growth = Growth {
        scale: 8,
        max_ratio: 20,
        noise_floor: Duration::from_millis(400),
    };
    for unit in ["<section>a</section>", "</section>", "<p>& "] {
        assert_linear(&growth, |n| unit.repeat(n), 4_000, through_keeping);
    }
}
