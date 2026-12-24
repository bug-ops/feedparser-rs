//! Acceptance tests for #804: `fprs show` takes its word boundaries from the parsed tree. Run
//! against the built binary, no network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

fn run(args: &[&str], stdin: &str) -> Value {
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

/// The `text` that `show` prints for an item whose `element` holds `html`.
fn shown_text(element: &str, html: &str) -> String {
    let feed = format!(
        "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\
         <channel><title>t</title><item><guid>g</guid>\
         <{element}><![CDATA[{html}]]></{element}></item></channel></rss>"
    );
    let fetched = run(&["fetch", "-"], &feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    let shown = run(&["show", "-", "--id", id], &feed);
    shown["text"].as_str().expect("text").to_string()
}

fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

fn assert_lines_in(element: &str, html: &str, expected: &[&str]) {
    let text = shown_text(element, html);
    assert_eq!(lines(&text), expected, "{element} {html}: {text:?}");
}

fn assert_lines(html: &str, expected: &[&str]) {
    for element in ["content:encoded", "description"] {
        assert_lines_in(element, html, expected);
    }
}

#[test]
fn show_separates_blocks_that_have_no_end_tag() {
    // In `description` such a value is plain text and is shown as written.
    assert_lines_in("content:encoded", "<section>a<section>b", &["a", "b"]);
}

#[test]
fn show_prints_no_tag_for_a_long_run_of_unclosed_inner_blocks() {
    let html = "<article><section>w</article>".repeat(101);
    let text = shown_text("content:encoded", &html);
    assert!(!text.contains('<'), "tags are shown");
    assert_eq!(lines(&text), ["w"; 101]);
}

#[test]
fn show_separates_blocks_after_an_end_tag_that_closes_an_element_around_svg() {
    assert_lines(
        "<div><svg></div><section>a</section><section>b</section></svg>",
        &["a", "b"],
    );
}

#[test]
fn show_prints_plaintext_content_as_written() {
    assert_lines(
        "<plaintext></plaintext><section>a</section>",
        &["</plaintext><section>a</section>"],
    );
}

#[test]
fn show_separates_a_block_closed_from_a_style_in_svg() {
    assert_lines(
        "<article>a<svg><style></article> tail</style>",
        &["a", "tail"],
    );
}
