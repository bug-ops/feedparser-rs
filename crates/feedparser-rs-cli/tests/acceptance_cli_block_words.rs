//! Acceptance tests for #784: `fprs` keeps word boundaries of block elements that sanitizing
//! removes. Run against the built binary, no network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

fn run_with_stdin(args: &[&str], stdin: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fprs"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn fprs");
    let mut pipe = child.stdin.take().expect("stdin is piped");
    pipe.write_all(stdin.as_bytes()).expect("write the feed");
    drop(pipe);
    let output = child.wait_with_output().expect("wait for fprs");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("stdout is one JSON document")
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The `show` document of the only entry of `feed`.
fn shown(feed: &str) -> Value {
    let fetched = run_with_stdin(&["fetch", "-"], feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    run_with_stdin(&["show", "-", "--id", id], feed)
}

fn item_feed(item: &str) -> String {
    format!(
        "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\
         <channel><title>t</title><item><guid>g</guid>{item}</item></channel></rss>"
    )
}

fn shown_text(html: &str) -> String {
    let feed = item_feed(&format!("<description>{}</description>", escape(html)));
    shown(&feed)["text"].as_str().expect("text").to_string()
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().filter(|line| !line.is_empty()).collect()
}

#[test]
fn show_separates_words_at_every_removed_block_element() {
    for tag in [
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
    ] {
        let text = shown_text(&format!("<{tag}>a</{tag}><{tag}>b</{tag}>"));
        assert_eq!(lines(&text), ["a", "b"], "{tag}");
    }
}

#[test]
fn show_separates_words_at_uppercase_and_attributed_block_tags() {
    let text = shown_text("<SECTION class=\"x\">a</SECTION><Article>b</Article>");
    assert_eq!(lines(&text), ["a", "b"]);
}

#[test]
fn show_separates_a_block_nested_in_a_paragraph() {
    let text = shown_text("<p>one<section>two</section>three</p>");
    assert_eq!(lines(&text), ["one", "two", "three"]);
}

#[test]
fn show_separates_words_in_content_encoded() {
    let feed = item_feed(
        "<content:encoded><![CDATA[<figure>a</figure><figcaption>b</figcaption>]]></content:encoded>",
    );
    let shown = shown(&feed);
    assert_eq!(lines(shown["text"].as_str().expect("text")), ["a", "b"]);
}

#[test]
fn fetch_separates_words_of_titles_at_removed_blocks() {
    let blocks = escape("<section>a</section><section>b</section>");
    let feed = format!(
        "<rss version=\"2.0\"><channel><title>{blocks}</title>\
         <item><guid>g</guid><title>{blocks}</title></item></channel></rss>"
    );
    let fetched = run_with_stdin(&["fetch", "-"], &feed);
    assert_eq!(fetched["title"], "a b");
    assert_eq!(fetched["entries"][0]["title"], "a b");
}

#[test]
fn fetch_keeps_a_feed_title_of_paragraphs_on_one_line() {
    let feed = format!(
        "<rss version=\"2.0\"><channel><title>{}</title></channel></rss>",
        escape("<p>a</p><p>b</p>")
    );
    assert_eq!(run_with_stdin(&["fetch", "-"], &feed)["title"], "a b");
}

#[test]
fn show_drops_script_and_style_whitespace_as_before() {
    for (raw, block) in [("script", "p"), ("style", "div")] {
        let html = format!("Intro text<{raw}>\nfoo();\n</{raw}><{block}>next</{block}>");
        assert_eq!(shown_text(&html), "Intro text\nnext", "{raw}");
    }
}

#[test]
fn show_keeps_lookalike_text_unchanged() {
    let value = "List<Address> and <svg> in Rust";
    assert_eq!(shown_text(value), value);
}

#[test]
fn show_keeps_tags_inside_raw_text_elements() {
    for raw in ["textarea", "title", "xmp", "iframe", "noscript"] {
        let text = shown_text(&format!("<{raw}>a <section> b</{raw}>"));
        assert_eq!(text, "a <section> b", "{raw}");
    }
}
