//! Acceptance tests for #792: `fprs show` keeps word boundaries and hidden content in rare
//! shapes around block elements. Run against the built binary, no network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

const SECTIONS: &str = "<section>a</section><section>b</section>";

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

fn shown_text(html: &str) -> String {
    shown(html).expect("text")
}

/// The `text` that `show` prints for `html`, `None` when nothing is left to show.
fn shown(html: &str) -> Option<String> {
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
    shown["text"].as_str().map(str::to_string)
}

fn lines(html: &str) -> Vec<String> {
    shown_text(html)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[test]
fn show_separates_blocks_after_an_opener_in_a_comment_or_raw_body() {
    for hidden in [
        "<!-- <textarea> -->",
        "<script>var s = '<textarea>';</script>",
        "<style>/* <textarea> */</style>",
    ] {
        assert_eq!(
            lines(&format!("{hidden}{SECTIONS}")),
            ["a", "b"],
            "{hidden}"
        );
    }
}

#[test]
fn show_does_not_let_a_stray_block_end_tag_close_a_div() {
    for html in [
        "<button>w0<div></article>w1</button>w2",
        "<section><button>w0<div></article>w1</button>w2</section>",
    ] {
        let text = shown_text(html);
        assert!(!text.contains("w1w2"), "{html}: {text:?}");
        assert!(
            text.contains("w1") && text.contains("w2"),
            "{html}: {text:?}"
        );
    }
}

#[test]
fn show_keeps_blocks_inside_foreign_content_hidden() {
    for html in [
        "<svg><section>hid</section></svg>z",
        "<math><section>hid</section></math>z",
        // Critic M1: the slash belongs to the unquoted value, so `svg` stays open.
        "<svg width=1/><section>hid</section></svg>z",
    ] {
        assert_eq!(lines(html), ["z"], "{html}");
    }
}

#[test]
fn show_separates_blocks_around_self_closed_or_left_foreign_content() {
    // Regression guards.
    for (prefix, expected) in [
        ("<svg/>", vec!["a", "b"]),
        ("<svg><p>q</p>", vec!["q", "a", "b"]),
        // Critic M3: self-closed raw-text elements in `svg` hold nothing.
        ("<svg><style/></svg>", vec!["a", "b"]),
        ("<svg><script/></svg>", vec!["a", "b"]),
    ] {
        let html = match prefix {
            "<svg><p>q</p>" => format!("{prefix}{SECTIONS}</svg>"),
            _ => format!("{prefix}{SECTIONS}"),
        };
        assert_eq!(lines(&html), expected, "{html}");
    }
}

/// Blocks in an `svg` that never ends are part of it, as for `sanitize_feed`.
#[test]
fn show_prints_nothing_of_blocks_in_an_unclosed_svg() {
    for prefix in ["<svg>", "<svg><font>"] {
        assert_eq!(shown(&format!("{prefix}{SECTIONS}")), None, "{prefix}");
    }
}

/// Critic M4: a regression guard for a value that opens very many foreign elements.
#[test]
fn show_handles_many_foreign_openers() {
    let html = format!("{}<section>a</section>", "<svg>".repeat(40_000));
    // Nested past the depth bound, the value is shown as written, cut to the text limit.
    let text = shown_text(&html);
    let shown = text.trim_end_matches('…');
    assert!(
        shown.starts_with("<svg><svg>") && html.starts_with(shown),
        "{text}"
    );
}
