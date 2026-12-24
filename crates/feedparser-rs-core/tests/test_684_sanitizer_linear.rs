//! #684: sanitizing text must not be quadratic in the number of characters the
//! HTML serializer has to escape, whatever tree html5ever builds from the input.

#[path = "common/linear.rs"]
mod linear;

use std::time::Duration;

use feedparser_rs::util::sanitize::{sanitize_html, strip_tags};
use feedparser_rs::{ParseOptions, ParserLimits, parse, parse_with_limits, parse_with_options};
use linear::{Growth, thread_time};

const GROWTH: Growth = Growth {
    scale: 8,
    max_ratio: 20,
    // Above the jitter of a loaded runner, far below the quadratic times at these sizes.
    noise_floor: Duration::from_millis(400),
};

/// RSS with one item holding `html`, and `attributes` on the root element.
fn item_document(attributes: &str, html: &str) -> String {
    format!(
        "<rss version=\"2.0\"{attributes}><channel><item><description><![CDATA[{html}]]></description></item></channel></rss>"
    )
}

fn through_parse(html: &str) {
    let xml = item_document("", html);
    assert!(parse(xml.as_bytes()).is_ok_and(|feed| feed.entries.len() == 1));
}

/// Every URL resolved against this base costs the serializer all of its ampersands.
fn through_parse_under_ampersand_base(html: &str) {
    let base = format!(" xml:base=\"http://example.com/{}/\"", "&amp;".repeat(470));
    let summary = parse(item_document(&base, html).as_bytes())
        .ok()
        .and_then(|feed| feed.entries.first()?.summary.clone())
        .unwrap_or_default();
    assert!(
        summary.contains("src=\"http://example.com/&amp;&amp;"),
        "nothing resolved"
    );
    assert!(summary.contains("src=\"a\""), "budget never ran out");
    assert!(summary.len() <= html.len() * 24, "{} bytes", summary.len());
}

fn through_sanitize_html(html: &str) {
    std::hint::black_box(sanitize_html(html));
}

fn through_strip_tags(html: &str) {
    std::hint::black_box(strip_tags(html));
}

fn assert_linear(build: impl Fn(usize) -> String, n: usize, run: fn(&str)) {
    linear::assert_linear(&GROWTH, build, n, run);
}

/// Burns CPU for the square of the input length in nanoseconds, whatever the machine or profile.
fn quadratic(input: &str) {
    let len = u64::try_from(input.len()).unwrap_or(u64::MAX);
    let cost = Duration::from_nanos(len.saturating_mul(len));
    let mut spent = Duration::ZERO;
    while spent < cost {
        let (_, step) = thread_time(|| std::hint::black_box((0..1_000).sum::<u64>()));
        spent += step;
    }
}

#[test]
#[should_panic(expected = "not linear")]
fn assert_linear_rejects_quadratic_time() {
    assert_linear(|n| "x".repeat(n), 3_000, quadratic);
}

#[cfg(unix)]
#[test]
fn thread_time_ignores_time_off_the_cpu() {
    let pause = Duration::from_millis(200);
    let ((), spent) = thread_time(|| std::thread::sleep(pause));
    assert!(spent < pause / 2);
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
    parse_bare_ampersands_in_paragraph_is_linear: repeated("<p>", "& "), 4_000;
    parse_no_break_spaces_is_linear: repeated("<p>", "\u{a0} "), 4_000;
    parse_left_guillemets_is_linear: repeated("<p>", "\u{ab} "), 4_000;
    parse_copyright_signs_is_linear: repeated("<p>", "\u{a9}"), 4_000;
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
        |n| format!("<a title=\"{}\">x</a>", "& ".repeat(n)), 4_000;
}

#[test]
fn parse_short_links_under_a_base_of_ampersands_is_linear() {
    let links = |n| "<img src=a>".repeat(n);
    assert_linear(links, 1_000, through_parse_under_ampersand_base);
}

#[test]
fn sanitize_html_bare_ampersands_is_linear() {
    assert_linear(repeated("<p>", "& "), 4_000, through_sanitize_html);
}

#[test]
fn strip_tags_bare_ampersands_is_linear() {
    assert_linear(repeated("<p>", "& "), 4_000, through_strip_tags);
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

const AMPERSANDS_PER_ATTRIBUTE: usize = 1_000;

/// A formatting element left open is cloned, attributes included, into every later paragraph.
#[test]
fn sanitize_html_cloned_formatting_attributes_are_not_amplified() {
    let input = format!(
        "<p><b title=\"{}\"></p>{}",
        "&".repeat(AMPERSANDS_PER_ATTRIBUTE),
        "<p>x</p>".repeat(200)
    );
    let out = sanitize_html(&input);
    assert!(!out.contains('<'), "a tag survived");
    assert!(
        out.len() <= input.len() * 6,
        "output of {} bytes",
        out.len()
    );
}

/// Shapes whose text html5ever merges into one node must fall back to escaped text.
#[test]
fn sanitize_html_merged_text_shapes_fall_back_to_escaped_text() {
    let tail = |prefix: &str, separator: &str| blocks(prefix, separator)(320);
    let shapes = [
        repeated("<p>", "& ")(16_000),
        repeated("<p>", "\u{a0} ")(16_000),
        repeated("<p>", "\u{ab} ")(16_000),
        repeated("<p>", "\u{a9}")(16_000),
        tail("", "</x>"),
        tail("<p>", "<tr>"),
        tail("<p>", "<td>"),
        tail("<table>", "<tr>"),
        tail("<table>", "<!---->"),
        tail("", "</>"),
        tail("<table>", "</3>"),
        tail("<table><tr><td></tr>", "<!---->"),
        format!("<a title=\"{}\">x</a>", "& ".repeat(16_000)),
    ];
    for shape in shapes {
        let out = sanitize_html(&shape);
        let head: String = shape.chars().take(40).collect();
        assert!(!out.contains('<'), "no fallback for {head:?}");
    }
}

#[test]
fn sanitize_html_under_budget_output_is_unchanged() {
    let cases = [
        (
            "<p>Fish &amp; Chips&nbsp;\u{ab}x\u{bb} \u{a9}</p>",
            "<p>Fish &amp; Chips&nbsp;\u{ab}x\u{bb} \u{a9}</p>",
        ),
        (
            "<a href=\"http://a/?x=1&amp;y=2\">l &lt; r</a>",
            "<a href=\"http://a/?x=1&amp;y=2\" rel=\"nofollow noopener noreferrer\">l &lt; r</a>",
        ),
        ("<p><b>a</p><p>b</p>", "<p><b>a</b></p><p><b>b</b></p>"),
    ];
    for (input, expected) in cases {
        assert_eq!(sanitize_html(input), expected, "{input}");
    }
}

fn description_items(count: usize, html: &str) -> String {
    let item = format!("<item><description><![CDATA[{html}]]></description></item>");
    format!(
        "<rss version=\"2.0\"><channel>{}</channel></rss>",
        item.repeat(count)
    )
}

fn special_element_shape(ends: usize) -> String {
    let run = format!("{}</span>", "\u{ab}".repeat(256));
    format!("{}<div>{}", "<span>".repeat(99), run.repeat(ends))
}

fn assert_document_falls_back(count: usize, html: &str) {
    let parsed = parse(description_items(count, html).as_bytes());
    assert!(parsed.is_ok_and(|feed| {
        feed.entries.len() == count
            && feed
                .entries
                .iter()
                .all(|e| e.summary.as_deref().is_some_and(|s| !s.contains('<')))
    }));
}

#[test]
fn parse_every_field_of_a_document_is_bounded() {
    assert_document_falls_back(50, &repeated("<p>", "& ")(4_000));
}

fn assert_document_parses_within(count: usize, html: &str, limit: Duration) {
    let xml = description_items(count, html);
    let mut limits = ParserLimits::default();
    limits.max_entries = count;
    limits.max_feed_size_bytes = xml.len();
    let (parsed, elapsed) = thread_time(|| parse_with_limits(xml.as_bytes(), limits));
    assert!(parsed.is_ok_and(|feed| feed.entries.len() == count));
    assert!(elapsed < limit, "{elapsed:?}");
}

#[test]
#[ignore = "32 MB document with a release-build bound; run with --release --run-ignored all"]
fn parse_document_of_bare_ampersands_within_one_second() {
    assert_document_parses_within(1_400, &"& ".repeat(11_500), Duration::from_secs(1));
}

#[test]
#[ignore = "32 MB document with a release-build bound; run with --release --run-ignored all"]
fn parse_document_of_bare_ampersands_in_paragraphs_within_two_seconds() {
    let html = format!("<p>{}", "& ".repeat(11_500));
    assert_document_parses_within(1_400, &html, Duration::from_secs(2));
}

#[test]
#[ignore = "96 MB document with a release-build bound; run with --release --run-ignored all"]
fn parse_document_of_blocked_end_tags_within_three_seconds() {
    assert_document_parses_within(1_800, &special_element_shape(99), Duration::from_secs(3));
}

fn fixture_paths(dir: &std::path::Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            paths.extend(fixture_paths(&path)?);
        } else {
            paths.push(path);
        }
    }
    Ok(paths)
}

#[test]
fn sanitize_html_fixture_markup_is_never_downgraded_to_escaped_text() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut options = ParseOptions::default();
    options.sanitize_html = false;
    let mut checked = 0;
    for path in fixture_paths(&root)? {
        let Ok(feed) = parse_with_options(&std::fs::read(&path)?, &options) else {
            continue;
        };
        let raw = feed.entries.iter().flat_map(|e| {
            e.content
                .iter()
                .map(|c| c.value.as_str())
                .chain(e.summary.as_deref())
        });
        for value in raw.filter(|v| v.contains("</") && !v.contains("&lt;/")) {
            let out = sanitize_html(value);
            assert!(!out.contains("&lt;/"), "{}: {value}", path.display());
            checked += 1;
        }
    }
    assert!(checked > 0, "no markup found in the fixtures");
    Ok(())
}
