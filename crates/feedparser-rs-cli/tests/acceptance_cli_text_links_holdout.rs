//! Holdout acceptance tests for #769, #775 and #776.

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
    serde_json::from_slice(&output.stdout).expect("stdout is one JSON document")
}

fn rss(item: &str) -> String {
    format!("<rss version=\"2.0\"><channel><title>t</title><item>{item}</item></channel></rss>")
}

#[test]
fn show_separates_headings_quotes_and_divisions() {
    let feed = rss(
        "<guid>g</guid><description><![CDATA[a<h2>b</h2>c<blockquote>d</blockquote>\
                    <div>e</div><ol><li>f</li></ol>g]]></description>",
    );
    let fetched = run_with_stdin(&["fetch", "-"], &feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    let shown = run_with_stdin(&["show", "-", "--id", id], &feed);
    assert_eq!(shown["text"], "a\nb\nc\nd\ne\nf\ng");
}

#[test]
fn fetch_checks_private_hosts_of_more_link_forms() {
    for (link, printed) in [
        ("FTP://169.254.169.254/x", None),
        ("feed:http:127.0.0.1/x", None),
        ("irc://192.168.1.1/c", None),
        ("irc://irc.example.net/c", Some("irc://irc.example.net/c")),
        ("//127.0.0.1:443/x", None),
        ("//example.com:8443/x", Some("//example.com:8443/x")),
    ] {
        let feed = rss(&format!(
            "<guid isPermaLink=\"false\">g</guid><link>{link}</link>"
        ));
        let doc = run_with_stdin(&["fetch", "-"], &feed);
        assert_eq!(doc["entries"][0]["link"].as_str(), printed, "{link}");
    }
}
