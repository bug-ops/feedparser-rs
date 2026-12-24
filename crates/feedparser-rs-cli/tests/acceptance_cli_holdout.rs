//! Holdout tests for `fprs` (#759): output bounds and hostile strings.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

fn run(args: &[&str], stdin: &str) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fprs"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn fprs");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(stdin.as_bytes())
        .expect("write the feed");
    let output = child.wait_with_output().expect("wait for fprs");
    (
        output.status.code(),
        String::from_utf8(output.stdout).expect("stdout is UTF-8"),
    )
}

fn ok(args: &[&str], stdin: &str) -> Value {
    let (code, stdout) = run(args, stdin);
    assert_eq!(code, Some(0), "{stdout}");
    assert!(stdout.len() <= 65_536, "{} bytes", stdout.len());
    serde_json::from_str(&stdout).expect("one JSON document")
}

fn rss(channel: &str) -> String {
    format!(r#"<rss version="2.0"><channel>{channel}</channel></rss>"#)
}

fn chars(value: &Value) -> usize {
    value.as_str().expect("string").chars().count()
}

#[test]
fn test_fetch_maximal_strings_stay_within_the_byte_bound() {
    let title = "é".repeat(1000);
    let link = format!("https://example.com/{}", "a".repeat(2000));
    let item = |n: usize| {
        format!("<item><guid>{n}</guid><title>{title}</title><link>{link}</link></item>")
    };
    let feed = rss(&format!(
        "<title>{title}</title>{}",
        (0..100).map(item).collect::<String>()
    ));
    let doc = ok(&["fetch", "-", "--limit", "100"], &feed);

    assert_eq!(doc["total_entries"], 100);
    assert_eq!(doc["truncated"], true);
    let entries = doc["entries"].as_array().expect("entries");
    assert!(!entries.is_empty() && entries.len() < 100);
    assert_eq!(entries[0]["title"], format!("{}…", "é".repeat(299)));
    assert_eq!(chars(&doc["title"]), 300);
}

#[test]
fn test_fetch_over_long_link_is_null() {
    let link = format!("https://example.com/{}", "a".repeat(2100));
    let feed = rss(&format!("<title>t</title><link>{link}</link>"));

    assert_eq!(ok(&["fetch", "-"], &feed)["link"], Value::Null);
}

#[test]
fn test_show_max_chars_and_byte_bound_truncate_text() {
    let feed = rss(&format!(
        "<title>t</title><item><guid>k</guid><description>{}</description></item>",
        "€".repeat(30_000)
    ));
    let id = ok(&["fetch", "-"], &feed)["entries"][0]["id"]
        .as_str()
        .expect("id")
        .to_string();
    for (extra, max) in [(&[][..], 4000), (&["--max-chars", "7"][..], 7)] {
        let args = [&["show", "-", "--id", &id], extra].concat();
        let doc = ok(&args, &feed);
        assert_eq!(chars(&doc["text"]), max);
        assert_eq!(doc["total_chars"], 30_000);
        assert_eq!(doc["truncated"], true);
    }
    // Every character is escaped or multi-byte; the document still fits.
    let quotes = rss(&format!(
        "<title>t</title><item><guid>k</guid><description>{}</description></item>",
        "\\\"".repeat(6000)
    ));
    ok(&["show", "-", "--id", &id, "--max-chars", "12000"], &quotes);
}

#[test]
fn test_output_drops_control_and_bidi_characters_and_keeps_titles_on_one_line() {
    let feed = rss(
        "<title>a&#x202E;b&#x9B;c\nd</title><item><guid>k</guid><description>x&#x2066;y&#x85;z</description></item>",
    );
    let doc = ok(&["fetch", "-"], &feed);
    let title = doc["title"].as_str().expect("title");
    assert_eq!(title, "abc d");

    let id = doc["entries"][0]["id"].as_str().expect("id");
    assert_eq!(ok(&["show", "-", "--id", id], &feed)["text"], "xyz");
}

#[test]
fn test_show_text_prefers_content_over_summary() {
    let feed = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title><entry><id>k</id>
        <summary>short</summary><content type="text">long</content></entry></feed>"#;
    let id = ok(&["fetch", "-"], feed)["entries"][0]["id"]
        .as_str()
        .expect("id")
        .to_string();

    assert_eq!(ok(&["show", "-", "--id", &id], feed)["text"], "long");
}
