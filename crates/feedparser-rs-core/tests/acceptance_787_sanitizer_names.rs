//! Acceptance tests for #787: an element named after an SVG or `MathML` one does not take the
//! text after it, while real foreign content and script stay removed.

#[path = "common/linear.rs"]
mod linear;

use std::time::Duration;

use feedparser_rs::util::sanitize::{sanitize_html, strip_tags};
use feedparser_rs::{Result, parse};
use linear::{Growth, assert_linear};

/// Every lowercase name ammonia 4.2.7 drops with its content in HTML, `script` and `style`
/// included in ammonia's own lists and excluded here.
const DROPPED_NAMES: &str = "abs and animate annotation annotation-xml apply approx arccos \
    arccosh arccot arccoth arccsc arccsch arcsec arcsech arcsin arcsinh arctan arctanh arg bind \
    bvar card cartesianproduct cbytes ceiling cerror ci circle cn codomain complexes compose \
    condition conjugate cos cosh cot coth cs csc csch csymbol curl declare defs degree desc \
    determinant diff discard divergence divide domain domainofapplication ellipse emptyset eq \
    equivalent eulergamma exists exp exponentiale factorial factorof false filter floor fn forall \
    g gcd geq grad gt ident imaginary imaginaryi implies in infinity int integers intersect \
    interval inverse lambda laplacian lcm leq limit line list ln log logbase lowlimit lt maction \
    maligngroup malignmark marker mask matrix matrixrow max mean median menclose merror metadata \
    mfenced mfrac mglyph mi min minus mlabeledtr mlongdiv mmultiscripts mn mo mode moment \
    momentabout mover mpadded mpath mphantom mprescripts mroot mrow ms mscarries mscarry msgroup \
    msline mspace msqrt msrow mstack mstyle msub msubsup msup mtable mtd mtext mtr munder \
    munderover naturalnumbers neq none not notanumber notin notprsubset notsubset or otherwise \
    outerproduct partialdiff path pattern pi piece piecewise plus polygon polyline power primes \
    product prsubset quotient rationals real reals rect reln rem root scalarproduct sdev sec sech \
    selector semantics sep set setdiff share sin sinh stop subset sum switch symbol tan tanh \
    tendsto text times transpose true tspan union uplimit use variance vector vectorproduct view \
    xor";

#[track_caller]
fn assert_keeps(out: &str, words: &[&str]) {
    for word in words {
        assert!(out.contains(word), "{word:?} lost: {out:?}");
    }
}

#[test]
fn sanitize_html_keeps_the_text_around_every_dropped_name() {
    let names: Vec<&str> = DROPPED_NAMES.split_whitespace().collect();
    assert_eq!(names.len(), 216);
    let lost: Vec<&str> = names
        .into_iter()
        .filter(|name| {
            let out = sanitize_html(&format!("before <{name}> after"));
            !(out.contains("before") && out.contains("after"))
        })
        .collect();
    assert!(lost.is_empty(), "text lost after: {lost:?}");
}

#[test]
fn sanitize_html_keeps_text_after_common_programming_names() {
    for tag in [
        "set", "int N=3", "in", "list", "text", "path", "max", "vector", "mi",
    ] {
        assert_keeps(&sanitize_html(&format!("aaa <{tag}> bbb")), &["aaa", "bbb"]);
    }
}

#[test]
fn strip_tags_keeps_text_after_dropped_names() {
    for tag in ["set", "int N=3", "vector", "mtext"] {
        assert_keeps(&strip_tags(&format!("aaa <{tag}> bbb")), &["aaa", "bbb"]);
    }
}

#[test]
fn sanitize_html_matches_dropped_names_in_any_case() {
    assert_keeps(
        &sanitize_html("aaa <SET> bbb <Int> ccc"),
        &["aaa", "bbb", "ccc"],
    );
}

#[test]
fn sanitize_html_keeps_the_content_of_a_closed_dropped_element() {
    assert_keeps(&sanitize_html("<list>aaa</list> bbb"), &["aaa", "bbb"]);
}

#[test]
fn parse_keeps_summary_and_title_of_the_issue_feed() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><item>\
          <description>&lt;p&gt;k&lt;/p&gt; aaa &lt;set&gt; bbb</description>\
          <title>xxx &lt;int N=3&gt; yyy</title></item></channel></rss>",
    )?;
    let entry = &feed.entries[0];
    assert_keeps(
        entry.summary.as_deref().unwrap_or_default(),
        &["aaa", "bbb"],
    );
    assert_keeps(entry.title.as_deref().unwrap_or_default(), &["xxx", "yyy"]);
    Ok(())
}

#[test]
fn sanitize_html_keeps_text_after_a_self_closed_or_closed_foreign_region() {
    assert_keeps(&sanitize_html("<svg/> aaa <set> bbb"), &["aaa", "bbb"]);
    assert_keeps(&sanitize_html("<math/> aaa <int> bbb"), &["aaa", "bbb"]);
    assert_keeps(
        &sanitize_html("<svg><p>q</p> aaa <set> bbb</svg> ccc"),
        &["aaa", "bbb", "ccc"],
    );
}

#[test]
fn sanitize_html_keeps_hidden_foreign_content_hidden() {
    // Regression guard: these outputs hold before the change too.
    for (input, expected) in [
        ("<svg><set>hid</set></svg>z", "z"),
        ("<svg><desc><p>q</p></desc></svg>z", "z"),
        ("<math><mtext><p>q</p></mtext></math>z", "z"),
    ] {
        assert_eq!(sanitize_html(input), expected, "{input:?}");
    }
}

#[test]
fn sanitize_html_treats_a_slash_in_an_unquoted_value_as_part_of_it() {
    // Critic M1: `<svg width=1/>` stays open. Regression guard.
    assert_eq!(
        sanitize_html("<svg width=1/><desc><p>hid</p></desc></svg>z"),
        "z"
    );
}

#[test]
fn sanitize_html_keeps_shown_text_when_an_end_tag_closes_an_outer_dropped_element() {
    // Critic M2.
    let out = sanitize_html("<mi>k <svg>x</mi> a <section>q</section> c");
    assert_keeps(&out, &["k", "a", "q", "c"]);
}

#[test]
fn sanitize_html_still_removes_script_and_style_content() {
    assert_eq!(
        sanitize_html("a<script>evil()</script><style>.x{}</style>b"),
        "ab"
    );
    let out = sanitize_html("aaa <set> bbb <script>evil()</script> ccc");
    assert_keeps(&out, &["aaa", "bbb", "ccc"]);
    assert!(!out.contains("evil"), "{out}");
}

#[test]
fn sanitize_html_leaves_textarea_content_and_attribute_values_alone() {
    // Regression guard.
    let out =
        sanitize_html("<textarea><set></textarea><a title=\"<set>\" href=\"http://e.org/\">l</a>");
    assert!(!out.contains("x-set"), "{out}");
}

#[test]
fn sanitize_html_runs_in_linear_time_on_repeated_dropped_names() {
    assert_linear(
        &Growth {
            scale: 8,
            max_ratio: 24,
            noise_floor: Duration::from_millis(100),
        },
        |n| "a <set></set> <math/> <svg></svg> ".repeat(n),
        500,
        |input| {
            std::hint::black_box(sanitize_html(input));
        },
    );
}
