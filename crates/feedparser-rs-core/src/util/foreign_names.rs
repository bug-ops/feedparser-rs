//! Renames the HTML elements that ammonia would delete together with their content.
//!
//! Ammonia removes an element named after an SVG or `MathML` one (`<set>`, `<list>`, `<int>`)
//! with everything it holds, and an unclosed one holds the rest of the value (#787). Under an
//! `x-` prefix it is an unknown element, which is unwrapped like any other. Ammonia still runs on
//! the result, so no safety property rests on this pass.

use super::html_tags::{Splice, Tag, TagKind, Tags};
use std::borrow::Cow;

/// The element names ammonia 4.2.7 drops with their content in HTML, `script` and `style` aside;
/// sorted and lowercase.
// Recheck on every ammonia bump: the drift test misses names that ammonia starts to drop.
const DROPPED_NAMES: &[&str] = &[
    "abs",
    "and",
    "animate",
    "annotation",
    "annotation-xml",
    "apply",
    "approx",
    "arccos",
    "arccosh",
    "arccot",
    "arccoth",
    "arccsc",
    "arccsch",
    "arcsec",
    "arcsech",
    "arcsin",
    "arcsinh",
    "arctan",
    "arctanh",
    "arg",
    "bind",
    "bvar",
    "card",
    "cartesianproduct",
    "cbytes",
    "ceiling",
    "cerror",
    "ci",
    "circle",
    "cn",
    "codomain",
    "complexes",
    "compose",
    "condition",
    "conjugate",
    "cos",
    "cosh",
    "cot",
    "coth",
    "cs",
    "csc",
    "csch",
    "csymbol",
    "curl",
    "declare",
    "defs",
    "degree",
    "desc",
    "determinant",
    "diff",
    "discard",
    "divergence",
    "divide",
    "domain",
    "domainofapplication",
    "ellipse",
    "emptyset",
    "eq",
    "equivalent",
    "eulergamma",
    "exists",
    "exp",
    "exponentiale",
    "factorial",
    "factorof",
    "false",
    "filter",
    "floor",
    "fn",
    "forall",
    "g",
    "gcd",
    "geq",
    "grad",
    "gt",
    "ident",
    "imaginary",
    "imaginaryi",
    "implies",
    "in",
    "infinity",
    "int",
    "integers",
    "intersect",
    "interval",
    "inverse",
    "lambda",
    "laplacian",
    "lcm",
    "leq",
    "limit",
    "line",
    "list",
    "ln",
    "log",
    "logbase",
    "lowlimit",
    "lt",
    "maction",
    "maligngroup",
    "malignmark",
    "marker",
    "mask",
    "matrix",
    "matrixrow",
    "max",
    "mean",
    "median",
    "menclose",
    "merror",
    "metadata",
    "mfenced",
    "mfrac",
    "mglyph",
    "mi",
    "min",
    "minus",
    "mlabeledtr",
    "mlongdiv",
    "mmultiscripts",
    "mn",
    "mo",
    "mode",
    "moment",
    "momentabout",
    "mover",
    "mpadded",
    "mpath",
    "mphantom",
    "mprescripts",
    "mroot",
    "mrow",
    "ms",
    "mscarries",
    "mscarry",
    "msgroup",
    "msline",
    "mspace",
    "msqrt",
    "msrow",
    "mstack",
    "mstyle",
    "msub",
    "msubsup",
    "msup",
    "mtable",
    "mtd",
    "mtext",
    "mtr",
    "munder",
    "munderover",
    "naturalnumbers",
    "neq",
    "none",
    "not",
    "notanumber",
    "notin",
    "notprsubset",
    "notsubset",
    "or",
    "otherwise",
    "outerproduct",
    "partialdiff",
    "path",
    "pattern",
    "pi",
    "piece",
    "piecewise",
    "plus",
    "polygon",
    "polyline",
    "power",
    "primes",
    "product",
    "prsubset",
    "quotient",
    "rationals",
    "real",
    "reals",
    "rect",
    "reln",
    "rem",
    "root",
    "scalarproduct",
    "sdev",
    "sec",
    "sech",
    "selector",
    "semantics",
    "sep",
    "set",
    "setdiff",
    "share",
    "sin",
    "sinh",
    "stop",
    "subset",
    "sum",
    "switch",
    "symbol",
    "tan",
    "tanh",
    "tendsto",
    "text",
    "times",
    "transpose",
    "true",
    "tspan",
    "union",
    "uplimit",
    "use",
    "variance",
    "vector",
    "vectorproduct",
    "view",
    "xor",
];

/// The names among [`DROPPED_NAMES`] that hold HTML inside `svg` and `math`, where renaming
/// them would show what is hidden there.
const HTML_HOLDERS: [&str; 7] = ["annotation-xml", "desc", "mi", "mn", "mo", "ms", "mtext"];

/// Decides tag by tag what is renamed. In `svg` and `math` the holders keep their name.
#[derive(Debug, Default)]
struct Renamer {
    /// Holder elements opened in `svg` or `math`, by index in [`HTML_HOLDERS`].
    kept: [usize; HTML_HOLDERS.len()],
    /// Renamed holder elements still open, by index in [`HTML_HOLDERS`].
    renamed: [usize; HTML_HOLDERS.len()],
}

impl Renamer {
    fn renames(&mut self, tag: &Tag<'_>, tags: &mut Tags<'_>) -> bool {
        if !tags.in_foreign() {
            self.kept = [0; HTML_HOLDERS.len()];
        }
        if !is_dropped(tag.name) {
            return false;
        }
        let holder = HTML_HOLDERS
            .iter()
            .position(|holder| holder.eq_ignore_ascii_case(tag.name));
        match holder {
            Some(holder) => self.renames_holder(holder, tag.kind, tags),
            None => !tags.may_be_text(),
        }
    }

    /// An end tag is renamed only if it closes a renamed start tag; the original element would
    /// otherwise stay open. One that closes it from inside `svg` or `math` ends them with it.
    fn renames_holder(&mut self, holder: usize, kind: TagKind, tags: &mut Tags<'_>) -> bool {
        match kind {
            TagKind::Start { self_closing } if tags.in_foreign() => {
                self.kept[holder] += usize::from(!self_closing);
                false
            }
            TagKind::Start { .. } => {
                self.renamed[holder] += 1;
                true
            }
            TagKind::End if self.kept[holder] > 0 => {
                self.kept[holder] -= 1;
                false
            }
            TagKind::End if self.renamed[holder] > 0 => {
                self.renamed[holder] -= 1;
                tags.leave_foreign();
                true
            }
            TagKind::End => false,
        }
    }
}

fn is_dropped(name: &str) -> bool {
    DROPPED_NAMES
        .binary_search_by(|listed| {
            listed
                .bytes()
                .cmp(name.bytes().map(|b| b.to_ascii_lowercase()))
        })
        .is_ok()
}

/// `markup` with `x-` before the names of the elements ammonia would delete with their content.
pub(super) fn rename(markup: &str) -> Cow<'_, str> {
    let mut renamer = Renamer::default();
    let mut splice = Splice::new(markup);
    let mut tags = Tags::new(markup);
    while let Some(tag) = tags.next() {
        if renamer.renames(&tag, &mut tags) {
            splice.replace(tag.name_at..tag.name_at, "x-");
        }
    }
    splice.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ammonia_drops(name: &str) -> bool {
        !ammonia::Builder::default()
            .clean(&format!("<{name}>kept</{name}>"))
            .to_string()
            .contains("kept")
    }

    #[test]
    fn every_listed_name_is_dropped_by_ammonia_and_no_longer_once_renamed() {
        assert!(DROPPED_NAMES.is_sorted());
        assert!(HTML_HOLDERS.iter().all(|name| is_dropped(name)));
        for name in DROPPED_NAMES {
            assert!(ammonia_drops(name), "{name} is kept by ammonia");
            assert!(!ammonia_drops(&format!("x-{name}")), "x-{name}");
        }
    }

    #[test]
    fn a_value_without_listed_names_is_borrowed() {
        for value in [
            "plain",
            "<p>a <b>b</b></p><svg><g-x/></svg>",
            "<!-- <set> --><a title='<set>'>",
            "<textarea><set></textarea><script><set></script>",
        ] {
            assert!(matches!(rename(value), Cow::Borrowed(_)), "{value:?}");
        }
    }

    #[test]
    fn start_and_end_tags_are_renamed_in_any_case() {
        assert_eq!(
            rename("<SET a=1>x</Set><set/>"),
            "<x-SET a=1>x</x-Set><x-set/>"
        );
        assert_eq!(
            rename("<svg><set></set></svg>"),
            "<svg><x-set></x-set></svg>"
        );
    }

    #[test]
    fn holders_keep_their_name_inside_svg_and_math() {
        for value in [
            "<svg><desc>a</desc></svg>",
            "<math><mtext></mtext><mi/></math>",
            "<svg><svg></svg><desc></svg>",
            "<svg width=1/><desc></desc></svg>",
            "<svg><desc></desc>",
            "a</desc></mi>",
        ] {
            assert!(matches!(rename(value), Cow::Borrowed(_)), "{value:?}");
        }
        for (value, renamed) in [
            ("<svg/><desc></desc>", "<svg/><x-desc></x-desc>"),
            (
                "<math></math><mi></mi></mi>",
                "<math></math><x-mi></x-mi></mi>",
            ),
        ] {
            assert_eq!(rename(value), renamed);
        }
    }

    #[test]
    fn an_end_tag_closing_a_renamed_holder_ends_the_region() {
        assert_eq!(rename("<mi><svg></mi><desc>"), "<x-mi><svg></x-mi><x-desc>");
        assert_eq!(
            rename("<mi><math><mi></mi></mi><mn>"),
            "<x-mi><math><mi></mi></x-mi><x-mn>"
        );
    }

    #[test]
    fn a_self_closed_raw_text_element_in_svg_does_not_stop_the_renaming() {
        assert_eq!(
            rename("<svg><style/></svg><set>"),
            "<svg><style/></svg><x-set>"
        );
        assert!(matches!(rename("<style/><set>"), Cow::Borrowed(_)));
    }
}
