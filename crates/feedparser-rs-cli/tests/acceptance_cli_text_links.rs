//! Acceptance tests for #769, #774, #775 and #776, run against the built binary.
//! No test needs the network.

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

fn rss(items: &str) -> String {
    format!("<rss version=\"2.0\"><channel><title>t</title>{items}</channel></rss>")
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The `text` that `show` prints for an entry with this HTML description.
fn shown_text(html: &str) -> String {
    let feed = rss(&format!(
        "<item><guid>g</guid><description>{}</description></item>",
        escape(html)
    ));
    let fetched = run_with_stdin(&["fetch", "-"], &feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    let shown = run_with_stdin(&["show", "-", "--id", id], &feed);
    shown["text"].as_str().expect("text").to_string()
}

/// The `link` that `fetch` prints for an entry with this link.
fn printed_link(link: &str) -> Value {
    let feed = rss(&format!(
        "<item><guid isPermaLink=\"false\">g</guid><link>{}</link></item>",
        escape(link)
    ));
    run_with_stdin(&["fetch", "-"], &feed)["entries"][0]["link"].clone()
}

#[test]
fn show_separates_words_at_block_starts_cells_rules_and_terms() {
    let html = "intro<p>para</p><table><tr><td>a</td><td>b</td></tr></table>x<hr>y\
                <dl><dt>t</dt><dd>d</dd></dl>";
    let text = shown_text(html);
    let lines: Vec<_> = text.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(
        lines,
        ["intro", "para", "a b", "x", "y", "t", "d"],
        "{text:?}"
    );
}

#[test]
fn show_puts_one_space_between_cells_and_none_before_the_first() {
    let text = shown_text("<table><tr><th>a </th><td>b</td><td>c</td></tr></table>");
    assert_eq!(text, "a b c");
}

#[test]
fn show_breaks_before_pre_and_lists() {
    assert_eq!(shown_text("a<pre>b</pre>c"), "a\nb\nc");
    assert_eq!(shown_text("a<ul><li>b</li></ul>"), "a\nb");
}

#[test]
fn fetch_drops_a_non_web_link_to_a_private_host() {
    for link in [
        "ftp://127.0.0.1/x",
        "feed://127.0.0.1/x",
        "ssh://10.0.0.1/x",
        "gopher://[::1]/x",
        "ftp://localhost/x",
        "ftp:127.0.0.1/x",
        "ftp:/127.0.0.1/x",
        "feed:http://127.0.0.1/x",
        "feed:https://192.168.0.1/x",
        "feed://http://127.0.0.1/x",
    ] {
        assert_eq!(printed_link(link), Value::Null, "{link}");
    }
}

#[test]
fn fetch_keeps_links_that_name_no_private_host() {
    for link in [
        "ftp://example.com/x",
        "feed://example.com/x",
        "feed:https://example.com/x",
        "mailto:a@example.com",
        "tel:+15551234567",
        "magnet:?xt=urn:btih:abc",
        "http://example.com/path?u=http://10.0.0.1/",
    ] {
        assert_eq!(printed_link(link), link, "{link}");
    }
}

#[test]
fn fetch_keeps_an_explicit_port_of_a_scheme_relative_link() {
    for link in [
        "//example.com:443/x",
        "//example.com:80/x",
        "//example.com/x",
    ] {
        assert_eq!(printed_link(link), link, "{link}");
    }
}

/// #774: macOS has no `/dev/full`. Passes before the change: it closes a coverage gap.
#[cfg(target_os = "linux")]
#[test]
fn fetch_with_unwritable_stdout_exits_1() {
    let full = std::fs::File::create("/dev/full").expect("open /dev/full");
    let mut child = Command::new(env!("CARGO_BIN_EXE_fprs"))
        .args(["fetch", "-"])
        .stdin(Stdio::piped())
        .stdout(full)
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fprs");
    let mut pipe = child.stdin.take().expect("stdin is piped");
    pipe.write_all(rss("").as_bytes()).expect("write the feed");
    drop(pipe);
    let output = child.wait_with_output().expect("wait for fprs");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!output.stderr.is_empty());
}
