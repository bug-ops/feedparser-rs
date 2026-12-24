//! Holdout tests for #784.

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

fn shown(feed: &str) -> Value {
    let fetched = run_with_stdin(&["fetch", "-"], feed);
    let id = fetched["entries"][0]["id"].as_str().expect("id");
    run_with_stdin(&["show", "-", "--id", id], feed)
}

fn shown_text(html: &str) -> String {
    let feed = format!(
        "<rss version=\"2.0\"><channel><title>t</title><item><guid>g</guid>\
         <description>{}</description></item></channel></rss>",
        escape(html)
    );
    shown(&feed)["text"].as_str().expect("text").to_string()
}

#[test]
fn show_separates_words_of_an_atom_html_content() {
    let feed = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>t</title><entry><id>g</id>\
         <content type=\"html\">{}</content></entry></feed>",
        escape("<aside>a</aside><nav>b</nav>")
    );
    let text = shown(&feed)["text"].as_str().expect("text").to_string();
    assert_eq!(
        text.lines().filter(|l| !l.is_empty()).collect::<Vec<_>>(),
        ["a", "b"]
    );
}

#[test]
fn show_keeps_plain_typed_content_as_written() {
    let value = "<section>a</section>";
    let feed = format!(
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>t</title><entry><id>g</id>\
         <content type=\"text\">{}</content></entry></feed>",
        escape(value)
    );
    assert_eq!(shown(&feed)["text"], value);
}

#[test]
fn show_keeps_removed_scripts_and_attributes_out_after_renaming() {
    let text = shown_text(
        "<section onclick=\"x()\"><script>alert(1)</script>a</section><footer>b</footer>",
    );
    assert_eq!(
        text.lines().filter(|l| !l.is_empty()).collect::<Vec<_>>(),
        ["a", "b"]
    );
}

#[test]
fn show_separates_words_after_a_closed_raw_text_element() {
    let text = shown_text("<textarea>q</textarea><section>a</section><section>b</section>");
    assert!(text.lines().any(|l| l == "a"), "{text:?}");
    assert!(text.lines().any(|l| l == "b"), "{text:?}");
}

#[test]
fn fetch_keeps_lookalike_titles_unchanged() {
    let value = "List<Address> and <svg> in Rust";
    let feed = format!(
        "<rss version=\"2.0\"><channel><title>{0}</title><item><guid>g</guid><title>{0}</title>\
         </item></channel></rss>",
        escape(value)
    );
    let fetched = run_with_stdin(&["fetch", "-"], &feed);
    assert_eq!(fetched["title"], value);
    assert_eq!(fetched["entries"][0]["title"], value);
}
