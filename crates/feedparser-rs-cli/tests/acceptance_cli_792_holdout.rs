//! Holdout acceptance tests for #792.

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

fn lines(html: &str) -> Vec<String> {
    let escaped = html
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let feed = format!(
        "<rss version=\"2.0\"><channel><title>t</title><item><guid>g</guid>\
         <description>{escaped}</description></item></channel></rss>"
    );
    let fetched = run(&["fetch", "-"], &feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    let shown = run(&["show", "-", "--id", id], &feed);
    shown["text"]
        .as_str()
        .expect("text")
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn show_separates_blocks_after_an_opener_in_an_uppercase_script() {
    let html = "<SCRIPT type=x><xmp></SCRIPT><nav>a</nav><nav>b</nav>";
    assert_eq!(lines(html), ["a", "b"]);
}

#[test]
fn show_keeps_blocks_hidden_in_nested_and_uppercase_foreign_content() {
    for html in [
        "<SVG><g><article>hid</article></g></SVG>z",
        "<svg><foreignObject><p>x</p><section>hid</section></foreignObject></svg>z",
    ] {
        assert_eq!(lines(html), ["z"], "{html}");
    }
}

#[test]
fn show_separates_blocks_after_self_closed_math() {
    let html = "<math/><article>a</article><article>b</article>";
    assert_eq!(lines(html), ["a", "b"]);
}
