//! Follows where the HTML parser enters and leaves `svg` and `math`, as far as tags tell it
//! without building the tree, so it can leave them while the parser has not and show what stays
//! hidden there: an `svg` in `math` is taken for a root even outside `annotation-xml`, where a
//! breakout tag under a `MathML` text element then ends both.

use super::html_tags::Tag;

/// The roots of foreign content, then the elements of `svg` and of `math` that hold HTML.
const NAMES: [&str; 11] = [
    "svg",
    "math",
    "desc",
    "foreignobject",
    "title",
    "annotation-xml",
    "mi",
    "mn",
    "mo",
    "ms",
    "mtext",
];
const SVG: usize = 0;
const MATH: usize = 1;
const ANNOTATION_XML: usize = 5;

/// Elements whose start tag ends foreign content; `font` does so only with some attributes.
const BREAKOUT: &[&str] = &[
    "b",
    "big",
    "blockquote",
    "body",
    "br",
    "center",
    "code",
    "dd",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "hr",
    "i",
    "img",
    "li",
    "listing",
    "menu",
    "meta",
    "nobr",
    "ol",
    "p",
    "pre",
    "ruby",
    "s",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "tt",
    "u",
    "ul",
    "var",
];

/// The open `svg` and `math` elements and the elements inside them that hold HTML.
#[derive(Default)]
pub(super) struct ForeignContent {
    /// Innermost last, by index in [`NAMES`].
    open: Vec<usize>,
    /// How many of `open` have each name, so that a stray end tag costs nothing.
    count: [usize; NAMES.len()],
}

impl ForeignContent {
    /// Whether an `svg` or `math` element is open, even if what is read now is HTML.
    pub(super) const fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Closes every `svg` and `math` element.
    pub(super) fn leave(&mut self) {
        self.open.clear();
        self.count = [0; NAMES.len()];
    }

    /// Takes a start tag, returning whether its element is read as part of `svg` or `math`.
    pub(super) fn start_tag(&mut self, tag: &Tag<'_>, self_closing: bool) -> bool {
        if self.root().is_some() && breaks_out(tag) {
            self.break_out();
        }
        let root = self.root();
        let frame = frame_of(tag.name).filter(|&frame| match root {
            _ if self_closing => false,
            // `svg` opens inside an `annotation-xml`, which is not told apart from other `math`.
            Some(root) => frame == root || frame == SVG || holds_html(root, frame, tag),
            // Inside an element that holds HTML, elements of its name nest.
            None => frame == SVG || frame == MATH || self.count[frame] > 0,
        });
        if let Some(frame) = frame {
            self.open.push(frame);
            self.count[frame] += 1;
        }
        root.is_some()
    }

    /// Takes an end tag.
    pub(super) fn end_tag(&mut self, name: &str) {
        if self.root().is_some()
            && (name.eq_ignore_ascii_case("p") || name.eq_ignore_ascii_case("br"))
        {
            self.break_out();
            return;
        }
        let Some(frame) = frame_of(name).filter(|&frame| self.count[frame] > 0) else {
            return;
        };
        while let Some(closed) = self.pop() {
            if closed == frame {
                break;
            }
        }
    }

    /// The `svg` or `math` whose content is read, unless HTML is.
    fn root(&self) -> Option<usize> {
        self.open
            .last()
            .copied()
            .filter(|&frame| frame == SVG || frame == MATH)
    }

    fn pop(&mut self) -> Option<usize> {
        let closed = self.open.pop()?;
        self.count[closed] -= 1;
        Some(closed)
    }

    /// Closes the foreign elements up to the nearest one that holds HTML.
    fn break_out(&mut self) {
        while self.root().is_some() {
            self.pop();
        }
    }
}

fn frame_of(name: &str) -> Option<usize> {
    NAMES
        .iter()
        .position(|frame| frame.eq_ignore_ascii_case(name))
}

fn holds_html(root: usize, frame: usize, tag: &Tag<'_>) -> bool {
    if root == SVG {
        return frame > MATH && frame < ANNOTATION_XML;
    }
    if frame != ANNOTATION_XML {
        return frame > ANNOTATION_XML;
    }
    tag.attributes()
        .find(|a| a.name.eq_ignore_ascii_case("encoding"))
        .and_then(|a| a.value)
        .is_some_and(|value| {
            let encoding = html_escape::decode_html_entities(value.raw);
            encoding.eq_ignore_ascii_case("text/html")
                || encoding.eq_ignore_ascii_case("application/xhtml+xml")
        })
}

fn breaks_out(tag: &Tag<'_>) -> bool {
    if tag.name.eq_ignore_ascii_case("font") {
        return tag.attributes().any(|a| {
            ["color", "face", "size"]
                .iter()
                .any(|name| a.name.eq_ignore_ascii_case(name))
        });
    }
    BREAKOUT
        .iter()
        .any(|name| tag.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::super::html_tags::Tags;

    #[test]
    fn annotation_xml_holds_html_only_in_an_html_encoding() {
        // A `<style>` hides the tags after it only where it is HTML.
        for (encoding, holds_html) in [
            ("application/xhtml+xml", true),
            ("Application/XHTML+XML", true),
            ("image/svg+xml", false),
        ] {
            let source = format!("<math><annotation-xml encoding='{encoding}'><style><a>");
            let names: Vec<_> = Tags::new(&source).map(|tag| tag.name).collect();
            let expected: &[&str] = if holds_html {
                &["math", "annotation-xml", "style"]
            } else {
                &["math", "annotation-xml", "style", "a"]
            };
            assert_eq!(names, expected, "{encoding}");
        }
    }
}
