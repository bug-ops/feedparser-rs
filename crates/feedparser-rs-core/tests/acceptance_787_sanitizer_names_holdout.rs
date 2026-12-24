//! Holdout acceptance tests for #787.

use feedparser_rs::util::sanitize::{sanitize_html, strip_tags};
use feedparser_rs::{Result, parse};

#[track_caller]
fn assert_keeps(out: &str, words: &[&str]) {
    for word in words {
        assert!(out.contains(word), "{word:?} lost: {out:?}");
    }
}

#[test]
fn parse_keeps_text_after_a_dropped_name_in_an_atom_html_summary() -> Result<()> {
    let feed = parse(
        b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><summary type=\"html\">\
          aaa &lt;vector&gt; bbb &lt;path d=\"x\"&gt; ccc</summary></entry></feed>",
    )?;
    assert_keeps(
        feed.entries[0].summary.as_deref().unwrap_or_default(),
        &["aaa", "bbb", "ccc"],
    );
    Ok(())
}

#[test]
fn sanitize_html_keeps_text_after_dropped_names_beside_foreign_content() {
    assert_keeps(
        &sanitize_html("<math><mi>x</mi></math> aaa <list> bbb"),
        &["aaa", "bbb"],
    );
    assert_keeps(
        &strip_tags("aaa <text> bbb <svg></svg> ccc"),
        &["aaa", "bbb", "ccc"],
    );
}

#[test]
fn sanitize_html_keeps_nested_and_unclosed_foreign_content_hidden() {
    for (input, expected) in [
        ("<svg><svg></svg><set>hid</set></svg>z", "z"),
        ("<svg><desc><desc></desc><p>q</p></desc></svg>z", "z"),
        (
            "<math><annotation-xml><p>q</p></annotation-xml></math>z",
            "<p>q</p>z",
        ),
    ] {
        assert_eq!(sanitize_html(input), expected, "{input:?}");
    }
}

#[test]
fn sanitize_html_leaves_comments_and_unfinished_tags_without_the_prefix() {
    for input in [
        "a<!-- <set> -->b",
        "a <b title=\"<set>\">b</b>",
        "a <set title=\"q",
    ] {
        let out = sanitize_html(input);
        assert!(!out.contains("x-set"), "{input:?}: {out:?}");
    }
}
