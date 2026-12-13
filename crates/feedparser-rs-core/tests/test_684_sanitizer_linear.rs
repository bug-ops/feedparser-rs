//! #684: sanitizing text must not be quadratic in the number of characters the
//! HTML serializer has to escape, whatever tree html5ever builds from the input.

use std::time::{Duration, Instant};

use feedparser_rs::parse;
use feedparser_rs::util::sanitize::{sanitize_html, strip_tags};

const SCALE: usize = 8;
const MAX_RATIO: u32 = 20;
const NOISE_FLOOR: Duration = Duration::from_millis(100);

fn fastest(input: &str, run: fn(&str)) -> Duration {
    (0..3)
        .map(|_| {
            let start = Instant::now();
            run(input);
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn through_parse(html: &str) {
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><description><![CDATA[{html}]]></description></item></channel></rss>"
    );
    assert!(parse(xml.as_bytes()).is_ok_and(|feed| feed.entries.len() == 1));
}

fn through_sanitize_html(html: &str) {
    std::hint::black_box(sanitize_html(html));
}

fn through_strip_tags(html: &str) {
    std::hint::black_box(strip_tags(html));
}

/// Time for `SCALE` times the repetitions must grow linearly, not quadratically.
fn assert_linear(build: impl Fn(usize) -> String, n: usize, run: fn(&str)) {
    let small = fastest(&build(n), run);
    let big = fastest(&build(n * SCALE), run);
    let allowed = (small * MAX_RATIO).max(NOISE_FLOOR);
    assert!(
        big <= allowed,
        "n={n}: {small:?}, n={}: {big:?}, allowed {allowed:?}",
        n * SCALE
    );
}

/// `prefix` followed by `m` copies of 100 ampersands and `separator`.
fn blocks(prefix: &str, separator: &str) -> impl Fn(usize) -> String {
    let block = format!("{}{separator}", "&".repeat(100));
    let prefix = prefix.to_owned();
    move |m| format!("{prefix}{}", block.repeat(m))
}

fn repeated(prefix: &str, unit: &str) -> impl Fn(usize) -> String {
    let (prefix, unit) = (prefix.to_owned(), unit.to_owned());
    move |n| format!("{prefix}{}x", unit.repeat(n))
}

macro_rules! linear {
    ($($name:ident: $build:expr, $n:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_linear($build, $n, through_parse);
        }
    )*};
}

linear! {
    parse_bare_ampersands_in_paragraph_is_linear: repeated("<p>", "& "), 2_000;
    parse_no_break_spaces_is_linear: repeated("<p>", "\u{a0} "), 2_000;
    parse_left_guillemets_is_linear: repeated("<p>", "\u{ab} "), 2_000;
    parse_copyright_signs_is_linear: repeated("<p>", "\u{a9}"), 2_000;
    parse_stray_end_tags_is_linear: blocks("", "</x>"), 40;
    parse_unknown_start_tags_is_linear: blocks("", "<x>"), 40;
    parse_ignored_tr_in_body_is_linear: blocks("<p>", "<tr>"), 40;
    parse_ignored_td_in_body_is_linear: blocks("<p>", "<td>"), 40;
    parse_foster_parented_rows_is_linear: blocks("<table>", "<tr>"), 40;
    parse_foster_parented_comments_is_linear: blocks("<table>", "<!---->"), 40;
    parse_ignored_tags_in_select_is_linear: blocks("<select>", "<x>"), 40;
    parse_end_tags_blocked_by_special_element_is_linear:
        |m| format!("{}<div>{}", "<span>".repeat(99), format!("{}</span>", "\u{ab}".repeat(256)).repeat(m)), 10;
    parse_stray_list_item_end_tags_is_linear: blocks("<ul>", "</li>"), 40;
    parse_stray_heading_end_tags_is_linear: blocks("<p>", "</h2>"), 40;
    parse_empty_end_tags_is_linear: blocks("", "</>"), 40;
    parse_bogus_end_comments_in_table_is_linear: blocks("<table>", "</3>"), 40;
    parse_bogus_bang_comments_in_table_is_linear: blocks("<table>", "<!x>"), 40;
    parse_bogus_pi_comments_in_table_is_linear: blocks("<table>", "<?x>"), 40;
    parse_comments_after_implicitly_closed_cell_is_linear:
        blocks("<table><tr><td></tr>", "<!---->"), 40;
    parse_comments_after_implicitly_closed_body_is_linear:
        blocks("<table><tbody><tr><td></tbody>", "<!---->"), 40;
    parse_ampersands_in_attribute_value_is_linear:
        |n| format!("<a title=\"{}\">x</a>", "& ".repeat(n)), 2_000;
}

#[test]
fn sanitize_html_bare_ampersands_is_linear() {
    assert_linear(repeated("<p>", "& "), 2_000, through_sanitize_html);
}

#[test]
fn strip_tags_bare_ampersands_is_linear() {
    assert_linear(repeated("<p>", "& "), 2_000, through_strip_tags);
}

#[test]
fn sanitize_html_over_budget_text_yields_no_tag_and_decodes_once() {
    let input = format!("<p>&amp;amp; {}</p>", "& ".repeat(20_000));
    let out = sanitize_html(&input);
    assert!(!out.contains('<'), "a tag survived");
    assert!(
        out.contains("&amp;amp; &amp; "),
        "references must be decoded once"
    );
}

#[test]
fn sanitize_html_ordinary_markup_with_entities_is_not_downgraded() {
    let row = "<tr><td>&nbsp;a&nbsp;&amp;&nbsp;b&nbsp;</td></tr>";
    let out = sanitize_html(&format!("<table>{}</table>", row.repeat(500)));
    assert!(out.starts_with("<table><tbody><tr><td>&nbsp;a&nbsp;&amp;&nbsp;b"));
}
