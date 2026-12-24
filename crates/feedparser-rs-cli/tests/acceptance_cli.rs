//! Acceptance tests for `fprs` (#759, `specs/cli/spec.md`), run against the built binary.
//! No test needs the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]
#![expect(clippy::panic, reason = "a helper reports the unparsable output")]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Run {
    /// The single JSON document on stdout, checking the newline and the byte bound (FR-004, FR-009).
    fn json(&self) -> Value {
        assert!(self.stdout.len() <= 65_536, "{} bytes", self.stdout.len());
        assert!(
            self.stdout.ends_with('\n'),
            "no trailing newline: {:?} (stderr: {})",
            self.stdout,
            self.stderr
        );
        serde_json::from_str(&self.stdout).unwrap_or_else(|err| {
            panic!(
                "stdout is not one JSON document: {err}: {:?} (stderr: {})",
                self.stdout, self.stderr
            )
        })
    }

    fn ok(&self) -> Value {
        let doc = self.json();
        assert_eq!(self.code, Some(0), "{doc}");
        assert_eq!(doc["ok"], true, "{doc}");
        doc
    }

    fn fails(&self, exit: i32, code: &str) -> Value {
        let doc = self.json();
        assert_eq!(self.code, Some(exit), "{doc}");
        assert_eq!(doc["ok"], false, "{doc}");
        assert_eq!(doc["error"]["code"], code, "{doc}");
        assert!(doc["error"]["message"].is_string(), "{doc}");
        assert!(doc["error"].get("status").is_none(), "{doc}");
        doc
    }
}

fn run_with_stdin(args: &[&str], stdin: &[u8]) -> Run {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fprs"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fprs");
    let mut pipe = child.stdin.take().expect("stdin is piped");
    let input = stdin.to_vec();
    // A rejected input may be closed before it is consumed.
    let writer = std::thread::spawn(move || drop(pipe.write_all(&input)));
    let output = child.wait_with_output().expect("wait for fprs");
    writer.join().expect("stdin writer");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("stdout is UTF-8"),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Run {
    run_with_stdin(args, b"")
}

fn fetch(feed: &str, extra: &[&str]) -> Run {
    let args = [&["fetch", "-"], extra].concat();
    run_with_stdin(&args, feed.as_bytes())
}

fn show(feed: &str, id: &str, extra: &[&str]) -> Run {
    let args = [&["show", "-", "--id", id], extra].concat();
    run_with_stdin(&args, feed.as_bytes())
}

fn temp_file(name: &str, content: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fprs-{}-{name}", std::process::id()));
    std::fs::write(&path, content).expect("write the fixture");
    path
}

fn rss(items: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title><link>https://example.com/</link>{items}</channel></rss>"#
    )
}

fn numbered(count: usize) -> String {
    let mut items = String::new();
    for n in 0..count {
        items.push_str(
            &["<item><guid>g", "</guid><title>t", "</title></item>"].join(&n.to_string()),
        );
    }
    rss(&items)
}

fn ids(doc: &Value) -> Vec<String> {
    doc["entries"]
        .as_array()
        .expect("entries is an array")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id is a string").to_string())
        .collect()
}

fn first_id(feed: &str) -> String {
    ids(&fetch(feed, &[]).ok()).swap_remove(0)
}

#[test]
fn test_fetch_document_members() {
    let feed = rss(
        "<item><guid>raw-guid</guid><title>First</title><link>https://example.com/1</link>\
         <pubDate>Tue, 03 Jun 2025 09:39:21 GMT</pubDate></item>",
    );
    let doc = fetch(&feed, &[]).ok();

    assert_eq!(doc["title"], "Feed");
    assert_eq!(doc["link"], "https://example.com/");
    assert_eq!(doc["bozo"], false);
    assert_eq!(doc["not_modified"], false);
    assert_eq!(doc["total_entries"], 1);
    assert_eq!(doc["truncated"], false);
    for member in ["bozo_exception", "status", "href", "etag", "modified"] {
        assert_eq!(doc.get(member), Some(&Value::Null), "{member}: {doc}");
    }
    let entry = &doc["entries"][0];
    assert_eq!(entry["title"], "First");
    assert_eq!(entry["link"], "https://example.com/1");
    assert_eq!(entry["published"], "2025-06-03T09:39:21Z");
    let id = entry["id"].as_str().expect("id");
    assert!(
        id.len() == 16 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "{id}"
    );
}

#[test]
fn test_fetch_published_falls_back_to_updated_and_drops_unparsed_dates() {
    let feed = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title>
        <entry><id>a</id><updated>2025-01-02T03:04:05Z</updated></entry>
        <entry><id>b</id><published>not a date</published></entry></feed>"#;
    let doc = fetch(feed, &[]).ok();

    assert_eq!(doc["entries"][0]["published"], "2025-01-02T03:04:05Z");
    assert_eq!(doc["entries"][1]["published"], Value::Null);
}

#[test]
fn test_fetch_limit_bounds_entries() {
    let feed = numbered(12);
    for (extra, expected, truncated) in [
        (&[][..], 10, true),
        (&["--limit", "0"][..], 0, true),
        (&["--limit", "100"][..], 12, false),
    ] {
        let doc = fetch(&feed, extra).ok();
        assert_eq!(ids(&doc).len(), expected, "{extra:?}");
        assert_eq!(doc["total_entries"], 12, "{extra:?}");
        assert_eq!(doc["truncated"], truncated, "{extra:?}");
    }
}

#[test]
fn test_fetch_from_path_matches_stdin() {
    let feed = numbered(2);
    let path = temp_file("path.xml", feed.as_bytes());
    let from_path = run(&["fetch", path.to_str().expect("UTF-8 path")]).ok();

    assert_eq!(from_path, fetch(&feed, &[]).ok());
}

#[test]
fn test_fetch_broken_feed_with_entries_succeeds_with_bozo() {
    let doc = fetch(
        "<rss version=\"2.0\"><channel><title>t</title><item><title>a</title></item>",
        &[],
    )
    .ok();

    assert_eq!(doc["bozo"], true);
    assert!(doc["bozo_exception"].is_string(), "{doc}");
    assert_eq!(doc["total_entries"], 1);
}

#[test]
fn test_fetch_nothing_extractable_does_not_echo_content() {
    for input in [
        "",
        "<html><body>secret-marker</body></html>",
        "secret-marker",
    ] {
        let run = fetch(input, &[]);
        run.fails(3, "nothing_extractable");
        assert!(!run.stdout.contains("secret-marker"), "{}", run.stdout);
    }
}

#[test]
fn test_fetch_well_formed_empty_feed_succeeds() {
    let doc = fetch(r#"<rss version="2.0"><channel></channel></rss>"#, &[]).ok();

    assert_eq!(doc["total_entries"], 0);
}

#[test]
fn test_fetch_unreadable_path_is_io() {
    run(&["fetch", "/nonexistent/fprs-feed.xml"]).fails(1, "io");
}

#[test]
fn test_fetch_input_over_32_mib_is_too_large() {
    let mut body = numbered(1).into_bytes();
    body.resize(32 * 1024 * 1024 + 1, b' ');
    run_with_stdin(&["fetch", "-"], &body).fails(1, "too_large");

    let path = temp_file("large.xml", &body);
    run(&["fetch", path.to_str().expect("UTF-8 path")]).fails(1, "too_large");
    std::fs::remove_file(path).expect("remove the fixture");
}

#[test]
fn test_fetch_blocked_url_without_network() {
    for url in [
        "http://127.0.0.1/",
        "HTTPS://10.0.0.1/feed",
        "http://169.254.169.254/",
        "http://[2002:7f00:1::]/",
        "http://localhost/",
    ] {
        run(&["fetch", url]).fails(1, "blocked_address");
    }
}

#[test]
fn test_usage_errors_are_json_with_exit_2() {
    let cases: &[&[&str]] = &[
        &[],
        &["nope"],
        &["fetch"],
        &["show", "-"],
        &["fetch", "-", "--limit", "101"],
        &["fetch", "-", "--limit", "x"],
        &["show", "-", "--id", "0", "--max-chars", "0"],
        &["show", "-", "--id", "0", "--max-chars", "12001"],
        &["fetch", "ftp://example.com/f"],
        &["fetch", "file:///etc/passwd"],
        &["fetch", "-", "--etag", "v"],
        &["fetch", "feed.xml", "--modified", "v"],
        &["fetch", "-", "--allow-private"],
        &["fetch", "http://"],
    ];
    for args in cases {
        let run = run(args);
        assert_eq!(run.code, Some(2), "{args:?}: {}", run.stdout);
        run.fails(2, "usage");
    }
}

#[test]
fn test_help_and_version_are_plain_text() {
    for args in [&["--help"][..], &["--version"], &["fetch", "--help"]] {
        let run = run(args);
        assert_eq!(run.code, Some(0), "{args:?}");
        assert!(!run.stdout.trim().is_empty(), "{args:?}");
        assert!(
            serde_json::from_str::<Value>(&run.stdout).is_err(),
            "{args:?}"
        );
    }
}

#[test]
fn test_closed_stdout_does_not_panic() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fprs"))
        .args(["fetch", "-", "--limit", "100"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fprs");
    drop(child.stdout.take());
    let feed = numbered(100);
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(feed.as_bytes())
        .expect("write the feed");
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("stderr is piped")
        .read_to_string(&mut stderr)
        .expect("read stderr");
    let status = child.wait().expect("wait for fprs");

    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        status.code().is_some_and(|code| code != 101),
        "{status:?}: {stderr}"
    );
}

#[test]
fn test_fetch_to_show_round_trip_over_every_entry() {
    let feed = rss("<item><guid>g</guid><title>with guid</title></item>\
         <item><title>no guid</title><link>https://example.com/2</link></item>\
         <item><description>body only</description></item>\
         <item><guid>dup</guid><title>one</title></item>\
         <item><guid>dup</guid><title>two</title></item>");
    let doc = fetch(&feed, &[]).ok();
    let all = ids(&doc);
    let mut unique = all.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 5, "{all:?}");
    for (entry, id) in doc["entries"].as_array().expect("entries").iter().zip(&all) {
        let shown = show(&feed, id, &[]).ok();
        assert_eq!(shown["id"], id.as_str());
        assert_eq!(shown["title"], entry["title"]);
    }
}

#[test]
fn test_ids_do_not_depend_on_order_or_limit() {
    let a = "<item><guid>a</guid><title>A</title></item>";
    let b = "<item><title>B</title><link>https://example.com/b</link></item>";
    let forward = ids(&fetch(&rss(&format!("{a}{b}")), &[]).ok());
    let mut backward = ids(&fetch(&rss(&format!("{b}{a}")), &[]).ok());
    backward.reverse();

    assert_eq!(forward, backward);
    assert_eq!(
        ids(&fetch(&rss(&format!("{a}{b}")), &["--limit", "1"]).ok()),
        forward[..1]
    );
}

#[test]
fn test_id_follows_the_source_id_not_the_body() {
    let feed = |body: &str| {
        rss(&format!(
            "<item><guid>k</guid><description>{body}</description></item>"
        ))
    };
    let id = first_id(&feed("old"));

    assert_eq!(first_id(&feed("new")), id);
    assert_eq!(show(&feed("new"), &id, &[]).ok()["text"], "new");
}

#[test]
fn test_show_document_members_and_plain_text() {
    let feed = rss(
        "<item><guid isPermaLink=\"false\">k</guid><title>T</title><description>&lt;p&gt;a&lt;/p&gt;\
         &lt;p&gt;b &amp;amp; c&lt;/p&gt;</description></item>",
    );
    let doc = show(&feed, &first_id(&feed), &[]).ok();

    assert_eq!(doc["title"], "T");
    assert_eq!(doc["bozo"], false);
    assert_eq!(doc["link"], Value::Null);
    assert_eq!(doc["published"], Value::Null);
    let text = doc["text"].as_str().expect("text");
    assert_eq!(
        text.lines()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>(),
        ["a", "b & c"]
    );
    assert_eq!(doc["total_chars"], text.chars().count());
    assert_eq!(doc["truncated"], false);
}

#[test]
fn test_show_plain_typed_value_is_not_stripped_or_decoded() {
    let feed = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title><entry><id>a</id>
        <content type="text">&lt;b&gt;x&lt;/b&gt; &amp;amp;</content></entry></feed>"#;
    let doc = show(feed, &first_id(feed), &[]).ok();

    assert_eq!(doc["text"], "<b>x</b> &amp;");
}

#[test]
fn test_show_without_body_has_null_text() {
    let feed = numbered(1);

    assert_eq!(show(&feed, &first_id(&feed), &[]).ok()["text"], Value::Null);
}

#[test]
fn test_show_unknown_id_is_entry_not_found() {
    show(&numbered(1), "0000000000000000", &[]).fails(3, "entry_not_found");
    show(&numbered(1), "g0", &[]).fails(3, "entry_not_found");
}

#[test]
fn test_fetch_input_of_exactly_32_mib_is_accepted() {
    let mut body = numbered(1).into_bytes();
    body.resize(32 * 1024 * 1024, b' ');
    let doc = run_with_stdin(&["fetch", "-"], &body).ok();

    assert_eq!(doc["total_entries"], 1);
}

#[test]
fn test_show_text_of_exactly_max_chars_is_not_truncated() {
    let feed = rss("<item><guid>k</guid><description>abcde</description></item>");
    let id = first_id(&feed);
    for (max, text, truncated) in [("5", "abcde", false), ("4", "abcd", true)] {
        let doc = show(&feed, &id, &["--max-chars", max]).ok();
        assert_eq!(doc["text"], text, "{max}");
        assert_eq!(doc["total_chars"], 5, "{max}");
        assert_eq!(doc["truncated"], truncated, "{max}");
    }
}

#[test]
fn test_id_without_source_id_does_not_follow_the_body() {
    // Any one of link, title and date is enough of a key.
    for key in [
        "<title>T</title>",
        "<link>https://example.com/e</link>",
        "<pubDate>Tue, 03 Jun 2025 09:39:21 GMT</pubDate>",
    ] {
        let feed = |body: &str| {
            rss(&format!(
                "<item>{key}<description>{body}</description></item>"
            ))
        };

        assert_eq!(first_id(&feed("old")), first_id(&feed("new")), "{key}");
    }
}
