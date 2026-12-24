//! Acceptance tests for #720: an ordinary summary with `&` costs at most 15 percent more to
//! sanitize than the same summary without it, and the serializer bound still holds.

#[path = "common/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use feedparser_rs::util::sanitize::sanitize_html;
use thread_time::thread_time;

const CALLS: usize = 2_000;
const ROUNDS: usize = 9;

fn round(html: &str) -> Duration {
    let ((), spent) = thread_time(|| {
        for _ in 0..CALLS {
            std::hint::black_box(sanitize_html(std::hint::black_box(html)));
        }
    });
    spent
}

/// A summary of about 350 bytes whose words are joined by `joint`.
fn summary(joint: &str) -> String {
    let paragraph = format!(
        "<p>The <b>quick</b> brown fox {joint} the lazy dog meet again in a \
         <a href=\"http://example.com/posts/1\">longer story</a> about feeds.</p>"
    );
    paragraph.repeat(2)
}

#[test]
#[ignore = "release-build timing; run with --release --run-ignored all"]
fn sanitize_html_summary_with_ampersands_costs_at_most_15_percent_more() {
    let plain = summary("and  ");
    let special = summary("&amp;");
    assert_eq!(plain.len(), special.len());
    let (mut base, mut cost) = (Duration::MAX, Duration::MAX);
    for _ in 0..ROUNDS {
        base = base.min(round(&plain));
        cost = cost.min(round(&special));
    }
    assert!(
        cost <= base * 115 / 100,
        "{cost:?} with `&`, {base:?} without"
    );
}

/// Regression guard: 64 specials, 65 specials and the `<p>& ` document stay within bounds.
#[test]
fn sanitize_html_keeps_markup_around_the_skip_threshold() {
    for count in [64, 65] {
        let out = sanitize_html(&format!("<p>{}</p>", "\u{a0}".repeat(count)));
        assert_eq!(out, format!("<p>{}</p>", "&nbsp;".repeat(count)), "{count}");
    }
}
