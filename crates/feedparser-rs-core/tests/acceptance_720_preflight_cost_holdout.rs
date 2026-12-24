//! Holdout tests for #720. Regression guards: they hold before and after the change.

use feedparser_rs::util::sanitize::sanitize_html;

#[test]
fn sanitize_html_rejects_cloned_attributes_on_both_sides_of_the_skip_threshold() {
    for count in [63, 64, 65, 1_000] {
        let input = format!(
            "<p><b title=\"{}\"></p>{}",
            "&".repeat(count),
            "<p>x</p>".repeat(2_000)
        );
        let out = sanitize_html(&input);
        assert!(out.len() <= input.len() * 6, "{count}: {} bytes", out.len());
    }
}
