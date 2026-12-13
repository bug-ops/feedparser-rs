//! #700, #701: prolog recovery and the namespace check take linear time on hostile input.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use feedparser_rs::{detect_format, parse};

const SCALE: usize = 4;
const MAX_RATIO: u32 = 6;
/// Below this, timer noise on a loaded machine decides the ratio. The quadratic scans
/// these tests guard against took seconds at the larger size.
const NOISE_FLOOR: Duration = Duration::from_millis(750);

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

fn detect(input: &str) {
    let _ = detect_format(input.as_bytes());
}

#[test]
fn detect_unterminated_sections_is_linear() {
    for opening in ["<!--", "<![CDATA[", "<?", "<!", "<script>", "<a "] {
        assert_linear(|n| opening.repeat(n), 25_000, detect);
        assert_linear(|n| format!("<x>{}", opening.repeat(n)), 25_000, detect);
    }
}

#[test]
fn parse_prefixed_attributes_before_their_declaration_is_linear() {
    let build = |n| {
        let attributes = (0..n).fold(String::new(), |mut all, i| {
            let _ = write!(all, " z:a{i}=\"\"");
            all
        });
        format!(
            "<rss version=\"2.0\"><channel><item><x{attributes} xmlns:z=\"u\"/></item></channel></rss>"
        )
    };
    assert_linear(build, 2_500, |input| {
        let _ = parse(input.as_bytes());
    });
}
