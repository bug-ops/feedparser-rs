//! The passes over markup follow where the HTML parser leaves `svg` and `math`, and read raw text
//! in HTML content only (#787, #788).

use feedparser_rs::util::sanitize::sanitize_html;
use feedparser_rs::{Result, parse};

#[track_caller]
fn assert_keeps(input: &str, word: &str) {
    let out = sanitize_html(input);
    assert!(out.contains(word), "{input:?} lost {word:?}: {out:?}");
}

#[test]
fn a_breakout_tag_ends_svg_and_math_for_the_names_that_hold_html() {
    for input in [
        "<svg><br>see <desc> rest",
        "<svg><p>x</p><desc> rest",
        "<p>use <math> here</p><p>and <mo> rest</p>",
        "<svg></br><mtext> rest",
        "<svg><font color=red>a<desc> rest",
        "<math><div></div><mi> rest",
        "<svg><foreignObject></foreignObject><g><ul></ul><ms> rest",
    ] {
        assert_keeps(input, "rest");
    }
}

#[test]
fn hidden_foreign_content_stays_hidden() {
    for input in [
        "<svg><desc><p>hid</p></desc></svg>z",
        "<svg><font><desc>hid</desc></svg>z",
        "<svg><foreignObject><br><desc>hid</desc></foreignObject></svg>z",
        "<math><mtext><p>hid</p></mtext></math>z",
        "<math><annotation-xml encoding=text/html><p></p><mi>hid</mi></annotation-xml></math>z",
        "<svg><desc></p><mtext>hid</mtext></desc></svg>z",
    ] {
        let out = sanitize_html(input);
        assert!(!out.contains("<desc") && !out.contains("x-"), "{out:?}");
        assert!(out.ends_with('z'), "{input:?}: {out:?}");
    }
    assert_eq!(sanitize_html("<svg><font><desc>hid</desc></svg>z"), "z");
    assert_eq!(sanitize_html("<math><mtext><p>q</p></mtext></math>z"), "z");
}

#[test]
fn a_raw_text_element_is_markup_in_svg_and_math() {
    for input in [
        "<svg><style></svg><set>rest",
        "<math><title></math><set>rest",
        "<math><annotation-xml><style></math><set>rest",
        "<svg><style></p><set>rest",
        "<int>a<svg><style>b</int> rest",
        "<set>a<svg><title>b</set> rest",
    ] {
        assert_keeps(input, "rest");
    }
}

#[test]
fn an_inner_base_applies_after_a_self_closed_raw_text_element_in_svg() -> Result<()> {
    for element in ["<title/>", "<style/>", "<textarea/>", "<script>"] {
        let xml = format!(
            "<rss version=\"2.0\" xml:base=\"http://root.org/\"><channel><item><description>\
             <![CDATA[<div xml:base=\"http://in.org/\"><svg>{element}</svg>]]>\
             <a href=\"p\">x</a></description></item></channel></rss>"
        );
        let feed = parse(xml.as_bytes())?;
        let out = feed.entries[0].summary.as_deref().unwrap_or_default();
        assert!(out.contains("href=\"http://in.org/p\""), "{element}: {out}");
    }
    Ok(())
}

/// `</div>` closes the `svg`, which tags alone do not tell, so the text element that follows is
/// taken for markup of the `svg`.
#[test]
fn the_prefix_does_not_show_in_text_after_an_svg_closed_unseen() {
    for element in ["textarea", "title", "xmp", "noembed", "iframe"] {
        let input = format!("<div><svg></div><{element}><set></{element}>z");
        let out = sanitize_html(&input);
        assert!(!out.contains("x-"), "{input:?}: {out:?}");
    }
    // An element left open keeps its names, so it must not take the end tags with it.
    assert_keeps("<int>a<svg><textarea>b</int> tail", "tail");
}

#[test]
fn a_tag_that_ends_svg_inside_a_text_element_of_it_is_still_followed() {
    for element in ["textarea", "xmp", "iframe"] {
        for end in ["<p>", "</p>", "</svg>"] {
            let input = format!("<svg><{element}>{end}</{element}><desc>rest");
            assert_keeps(&input, "rest");
        }
    }
}
