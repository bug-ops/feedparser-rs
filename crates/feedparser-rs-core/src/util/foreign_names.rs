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

/// The element that opens foreign content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root {
    Svg,
    Math,
}

impl Root {
    const fn of(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("svg") {
            Some(Self::Svg)
        } else if name.eq_ignore_ascii_case("math") {
            Some(Self::Math)
        } else {
            None
        }
    }
}

/// A `svg` or `math` element that is still open.
#[derive(Debug)]
struct Region {
    root: Root,
    /// Open elements named like the root, itself included.
    depth: usize,
    /// Holder elements opened inside, which keep their name, by index in [`HTML_HOLDERS`].
    holders: [usize; HTML_HOLDERS.len()],
}

/// Decides tag by tag what is renamed.
#[derive(Debug, Default)]
struct Renamer {
    region: Option<Region>,
    /// Renamed holder elements still open, by index in [`HTML_HOLDERS`].
    renamed: [usize; HTML_HOLDERS.len()],
}

impl Renamer {
    fn renames(&mut self, tag: &Tag<'_>) -> bool {
        if let Some(root) = Root::of(tag.name) {
            self.foreign(root, tag.kind);
            return false;
        }
        if !is_dropped(tag.name) {
            return false;
        }
        HTML_HOLDERS
            .iter()
            .position(|holder| holder.eq_ignore_ascii_case(tag.name))
            .is_none_or(|holder| self.renames_holder(holder, tag.kind))
    }

    fn foreign(&mut self, root: Root, kind: TagKind) {
        match (kind, &mut self.region) {
            (
                TagKind::Start {
                    self_closing: false,
                },
                None,
            ) => {
                self.region = Some(Region {
                    root,
                    depth: 1,
                    holders: [0; HTML_HOLDERS.len()],
                });
            }
            (
                TagKind::Start {
                    self_closing: false,
                },
                Some(region),
            ) if region.root == root => region.depth += 1,
            (TagKind::End, Some(region)) if region.root == root => {
                region.depth -= 1;
                if region.depth == 0 {
                    self.region = None;
                }
            }
            _ => {}
        }
    }

    /// An end tag is renamed only if it closes a renamed start tag; the original element would
    /// otherwise stay open. One that closes it from inside a region ends the region with it.
    fn renames_holder(&mut self, holder: usize, kind: TagKind) -> bool {
        match (kind, &mut self.region) {
            (TagKind::Start { self_closing }, Some(region)) => {
                region.holders[holder] += usize::from(!self_closing);
                false
            }
            (TagKind::Start { .. }, None) => {
                self.renamed[holder] += 1;
                true
            }
            (TagKind::End, region) => {
                if let Some(open) = region
                    .as_mut()
                    .map(|region| &mut region.holders[holder])
                    .filter(|open| **open > 0)
                {
                    *open -= 1;
                    return false;
                }
                if self.renamed[holder] == 0 {
                    return false;
                }
                self.renamed[holder] -= 1;
                self.region = None;
                true
            }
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
        if renamer.renames(&tag) {
            splice.replace(tag.name_at..tag.name_at, "x-");
        }
        // In `svg` and `math` a self-closed element is complete.
        if let TagKind::Start { self_closing } = tag.kind
            && !(self_closing && renamer.region.is_some())
        {
            tags.skip_raw_text(tag.name);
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
