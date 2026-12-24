//! Holdout tests for #804, against the built binary.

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
    let feed = format!(
        "<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel><title>t</title><item><guid>g</guid>\
         <content:encoded><![CDATA[{html}]]></content:encoded></item></channel></rss>"
    );
    let fetched = run(&["fetch", "-"], &feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    let shown = run(&["show", "-", "--id", id], &feed);
    shown["text"]
        .as_str()
        .expect("text")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn show_separates_other_unclosed_blocks_and_blocks_after_closed_math() {
    for html in [
        "<nav>a<aside>b",
        "<span><math></span><footer>a</footer><header>b</header></math>",
        "<p><svg></p><main>a</main><main>b</main>",
    ] {
        assert_eq!(lines(html), ["a", "b"], "{html}");
    }
}
