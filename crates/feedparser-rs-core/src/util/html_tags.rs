//! Start and end tags of a value, delimited as the HTML tokenizer does it, for the passes that
//! rewrite markup before ammonia parses it.
//!
//! Comments, declarations and quoted attribute values hold no tags. Reading stops at a construct
//! the value leaves unclosed. The content of an element such as `style` is raw text, and passed
//! over, in HTML but not in `svg` and `math`, which [`ForeignContent`] follows.

use super::foreign_content::ForeignContent;
use std::borrow::Cow;
use std::ops::Range;

/// Elements whose content the HTML parser reads as text.
const RAW_TEXT_ELEMENTS: &[&str] = &[
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "script",
    "style",
    "textarea",
    "title",
    "xmp",
];

/// The raw text elements whose text stays in sanitized output, unlike that of `script` and
/// `style`, and which an end tag ends, unlike `plaintext`.
const SHOWN_TEXT_ELEMENTS: [&str; 7] = [
    "iframe", "noembed", "noframes", "noscript", "textarea", "title", "xmp",
];

/// Which tag of an element this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TagKind {
    /// A start tag; `self_closing` if it ends in `/>`, which HTML heeds in SVG and `MathML` only.
    Start { self_closing: bool },
    /// An end tag.
    End,
}

/// One tag of a value.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tag<'a> {
    pub(super) kind: TagKind,
    /// The name as written.
    pub(super) name: &'a str,
    /// Offset of `name` in the value.
    pub(super) name_at: usize,
    source: &'a str,
}

impl<'a> Tag<'a> {
    pub(super) fn attributes(&self) -> impl Iterator<Item = Attribute<'a>> + use<'a> {
        let source = self.source;
        let mut at = self.name_at + self.name.len();
        std::iter::from_fn(move || match Step::read(source, at) {
            Step::Attribute(attribute, next) => {
                at = next;
                Some(attribute)
            }
            Step::Close { .. } | Step::Eof => None,
        })
    }
}

/// One attribute of a tag.
#[derive(Debug, Clone)]
pub(super) struct Attribute<'a> {
    pub(super) name: &'a str,
    pub(super) value: Option<AttributeValue<'a>>,
}

/// The value of an attribute, as written.
#[derive(Debug, Clone)]
pub(super) struct AttributeValue<'a> {
    /// The value without quotes, references not decoded.
    pub(super) raw: &'a str,
    /// Where the value stands in the source, quotes included.
    pub(super) span: Range<usize>,
}

/// What comes next inside a tag.
enum Step<'a> {
    Attribute(Attribute<'a>, usize),
    Close { self_closing: bool, next: usize },
    Eof,
}

impl<'a> Step<'a> {
    fn read(source: &'a str, mut at: usize) -> Self {
        let bytes = source.as_bytes();
        loop {
            at = skip_whitespace(bytes, at);
            match bytes.get(at) {
                None => return Self::Eof,
                Some(b'>') => {
                    return Self::Close {
                        self_closing: false,
                        next: at + 1,
                    };
                }
                Some(b'/') if bytes.get(at + 1) == Some(&b'>') => {
                    return Self::Close {
                        self_closing: true,
                        next: at + 2,
                    };
                }
                Some(b'/') => at += 1,
                Some(_) => return Self::attribute(source, at),
            }
        }
    }

    /// Reads the attribute that starts at `start`; its first byte belongs to the name, even `=`.
    fn attribute(source: &'a str, start: usize) -> Self {
        let bytes = source.as_bytes();
        let end = find_from(bytes, start + 1, |b| {
            b.is_ascii_whitespace() || matches!(b, b'/' | b'>' | b'=')
        });
        let name = text(source, start..end);
        let equals = skip_whitespace(bytes, end);
        if bytes.get(equals) != Some(&b'=') {
            return Self::Attribute(Attribute { name, value: None }, end);
        }
        let from = skip_whitespace(bytes, equals + 1);
        let (raw, span) = match bytes.get(from) {
            None => return Self::Eof,
            Some(b'>') => return Self::Attribute(Attribute { name, value: None }, from),
            Some(&quote @ (b'"' | b'\'')) => {
                let to = find_from(bytes, from + 1, |b| b == quote);
                if to == bytes.len() {
                    return Self::Eof;
                }
                (from + 1..to, from..to + 1)
            }
            Some(_) => {
                let to = find_from(bytes, from, |b| b.is_ascii_whitespace() || b == b'>');
                (from..to, from..to)
            }
        };
        let next = span.end;
        let value = Some(AttributeValue {
            raw: text(source, raw),
            span,
        });
        Self::Attribute(Attribute { name, value }, next)
    }
}

/// The tags of a value in order.
pub(super) struct Tags<'a> {
    source: &'a str,
    at: usize,
    foreign: ForeignContent,
    /// The [`SHOWN_TEXT_ELEMENTS`] found to have no end tag further on, so that each is searched
    /// for to the end of the value only once.
    unended: [bool; SHOWN_TEXT_ELEMENTS.len()],
    /// Where the last closed text element found in `svg` or `math` ends.
    text_end: usize,
}

impl<'a> Tags<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            foreign: ForeignContent::default(),
            unended: [false; SHOWN_TEXT_ELEMENTS.len()],
            text_end: 0,
        }
    }

    /// Whether the last tag read leaves an `svg` or `math` element open.
    pub(super) const fn in_foreign(&self) -> bool {
        self.foreign.is_open()
    }

    /// Whether the last tag read may be text to the parser: it stands in a closed text element
    /// of an `svg` or `math` that is still taken to be open.
    pub(super) const fn may_be_text(&self) -> bool {
        self.at <= self.text_end && self.in_foreign()
    }

    /// Closes `svg` and `math`, for a caller that knows an end tag to close something around them.
    pub(super) fn leave_foreign(&mut self) {
        self.foreign.leave();
    }

    /// Passes over the content of the element `name`, whose start tag was just read in HTML, if
    /// the parser reads it as text.
    fn skip_raw_text(&mut self, name: &str) {
        if !RAW_TEXT_ELEMENTS
            .iter()
            .any(|element| element.eq_ignore_ascii_case(name))
        {
            return;
        }
        // Nothing ends `plaintext`.
        let end = if name.eq_ignore_ascii_case("plaintext") {
            None
        } else {
            self.find_end_tag(name)
        };
        self.at = end.unwrap_or(self.source.len());
    }

    /// In `svg` and `math` such an element holds markup. An end tag such as `</div>` may have
    /// left them unseen though, so where a closed one ends is remembered.
    fn mark_closed_text(&mut self, name: &str) {
        // Not searching again inside one keeps this linear.
        if self.at < self.text_end {
            return;
        }
        let Some(element) = SHOWN_TEXT_ELEMENTS
            .iter()
            .position(|element| element.eq_ignore_ascii_case(name))
        else {
            return;
        };
        if self.unended[element] {
            return;
        }
        match self.find_end_tag(name) {
            Some(end) => self.text_end = end,
            None => self.unended[element] = true,
        }
    }

    /// Offset of the next end tag of the element `name`.
    fn find_end_tag(&self, name: &str) -> Option<usize> {
        let bytes = self.source.as_bytes();
        (self.at..bytes.len()).find(|&at| {
            let rest = &bytes[at..];
            rest.starts_with(b"</")
                && rest
                    .get(2..2 + name.len())
                    .is_some_and(|found| found.eq_ignore_ascii_case(name.as_bytes()))
                && rest
                    .get(2 + name.len())
                    .is_some_and(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
        })
    }

    /// Reads the tag whose name starts at `name_at`, returning it with the offset behind it.
    fn read_tag(&self, name_at: usize, is_end: bool) -> Option<(Tag<'a>, usize)> {
        let bytes = self.source.as_bytes();
        let name_end = find_from(bytes, name_at, |b| {
            b.is_ascii_whitespace() || matches!(b, b'/' | b'>')
        });
        let mut at = name_end;
        loop {
            match Step::read(self.source, at) {
                Step::Attribute(_, next) => at = next,
                Step::Close { self_closing, next } => {
                    let kind = if is_end {
                        TagKind::End
                    } else {
                        TagKind::Start { self_closing }
                    };
                    let tag = Tag {
                        kind,
                        name: text(self.source, name_at..name_end),
                        name_at,
                        source: self.source,
                    };
                    return Some((tag, next));
                }
                Step::Eof => return None,
            }
        }
    }
}

impl<'a> Iterator for Tags<'a> {
    type Item = Tag<'a>;

    fn next(&mut self) -> Option<Tag<'a>> {
        let bytes = self.source.as_bytes();
        let len = bytes.len();
        loop {
            let open = find_from(bytes, self.at, |b| b == b'<');
            let after = bytes.get(open + 1..)?;
            let tag = match after {
                [b'!', b'-', b'-', ..] => {
                    self.at = comment_end(bytes, open + 4);
                    continue;
                }
                [b'/', b'>', ..] => {
                    self.at = open + 3;
                    continue;
                }
                [b'/', first, ..] if first.is_ascii_alphabetic() => self.read_tag(open + 2, true),
                // A declaration, or what HTML reads as a comment.
                [b'!' | b'?', ..] | [b'/', _, ..] => {
                    self.at = (find_from(bytes, open + 2, |b| b == b'>') + 1).min(len);
                    continue;
                }
                [first, ..] if first.is_ascii_alphabetic() => self.read_tag(open + 1, false),
                _ => {
                    self.at = open + 1;
                    continue;
                }
            };
            let Some((tag, next)) = tag else {
                self.at = len;
                return None;
            };
            self.at = next;
            match tag.kind {
                TagKind::Start { self_closing } => {
                    if !self.foreign.start_tag(&tag, self_closing) {
                        self.skip_raw_text(tag.name);
                    } else if !self_closing {
                        self.mark_closed_text(tag.name);
                    }
                }
                TagKind::End => self.foreign.end_tag(tag.name),
            }
            return Some(tag);
        }
    }
}

/// Offset behind the comment whose text starts at `from`, or the length of `bytes`.
fn comment_end(bytes: &[u8], mut from: usize) -> usize {
    let text = bytes.get(from..).unwrap_or_default();
    if text.starts_with(b">") {
        return from + 1;
    }
    if text.starts_with(b"->") {
        return from + 2;
    }
    while from < bytes.len() {
        let dash = find_from(bytes, from, |b| b == b'-');
        match bytes.get(dash + 1..).unwrap_or_default() {
            [b'-', b'>', ..] => return dash + 3,
            [b'-', b'!', b'>', ..] => return dash + 4,
            _ => from = dash + 1,
        }
    }
    bytes.len()
}

/// `source` within `range`, which starts and ends at ASCII delimiters.
fn text(source: &str, range: Range<usize>) -> &str {
    source.get(range).unwrap_or_default()
}

/// Offset of the first byte at or after `from` that `matches`, or the length of `bytes`.
fn find_from(bytes: &[u8], from: usize, matches: impl Fn(u8) -> bool) -> usize {
    bytes
        .iter()
        .skip(from)
        .position(|&b| matches(b))
        .map_or(bytes.len(), |offset| from + offset)
}

fn skip_whitespace(bytes: &[u8], from: usize) -> usize {
    find_from(bytes, from, |b| !b.is_ascii_whitespace())
}

/// A copy of a value with some spans replaced, borrowed while there are none.
pub(super) struct Splice<'a> {
    source: &'a str,
    out: String,
    copied: usize,
}

impl<'a> Splice<'a> {
    pub(super) const fn new(source: &'a str) -> Self {
        Self {
            source,
            out: String::new(),
            copied: 0,
        }
    }

    /// Puts `with`, which is not empty, in place of `span`. Spans come in order.
    pub(super) fn replace(&mut self, span: Range<usize>, with: &str) {
        self.out
            .push_str(text(self.source, self.copied..span.start));
        self.out.push_str(with);
        self.copied = span.end;
    }

    pub(super) fn finish(mut self) -> Cow<'a, str> {
        if self.out.is_empty() {
            return Cow::Borrowed(self.source);
        }
        self.out
            .push_str(text(self.source, self.copied..self.source.len()));
        Cow::Owned(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(source: &str) -> Vec<String> {
        Tags::new(source)
            .map(|tag| match tag.kind {
                TagKind::Start {
                    self_closing: false,
                } => tag.name.to_string(),
                TagKind::Start { self_closing: true } => format!("{}/", tag.name),
                TagKind::End => format!("/{}", tag.name),
            })
            .collect()
    }

    #[test]
    fn tags_are_not_read_from_comments_declarations_or_quoted_values() {
        for source in [
            "<!-- <a> -->",
            "<!--> <b></b>",
            "<!---> <b></b>",
            "<!-- <a> --!> <b></b>",
            "<!DOCTYPE a><?pi <a?></ <a></><b></b>",
            "<b title='<a>' x=\"<c>\"></b>",
        ] {
            let found = names(source);
            assert!(!found.iter().any(|n| n == "a" || n == "c"), "{source:?}");
        }
    }

    #[test]
    fn a_slash_closes_a_tag_only_outside_an_unquoted_value() {
        assert_eq!(names("<svg width=1/>"), ["svg"]);
        assert_eq!(names("<svg width=1 /><br/>"), ["svg/", "br/"]);
        assert_eq!(names("<svg width='1'/>"), ["svg/"]);
        assert_eq!(names("<a / b>"), ["a"]);
    }

    #[test]
    fn an_unclosed_construct_ends_the_reading() {
        for source in ["<a <b>", "<a t='x> <b>", "<!-- <b>", "<! <b", "<a t="] {
            assert!(names(source).len() <= 1, "{source:?}");
        }
        assert!(names("<a t='x> <b>").is_empty());
    }

    #[test]
    fn attributes_carry_their_value_and_its_span() {
        let source = "<a x =  'p q' y=r/s z href>";
        let tag = Tags::new(source).next();
        let found: Vec<_> = tag
            .iter()
            .flat_map(Tag::attributes)
            .map(|a| (a.name, a.value.map(|v| (v.raw, text(source, v.span)))))
            .collect();
        assert_eq!(
            found,
            [
                ("x", Some(("p q", "'p q'"))),
                ("y", Some(("r/s", "r/s"))),
                ("z", None),
                ("href", None),
            ]
        );
    }

    #[test]
    fn raw_text_is_skipped_up_to_its_own_end_tag() {
        assert_eq!(
            names("<TextArea><a></textareas></textarea ><b>"),
            ["TextArea", "/textarea", "b"]
        );
        assert_eq!(names("<style/><a></style>"), ["style/", "/style"]);
    }

    #[test]
    fn closed_text_elements_of_svg_may_be_text_until_it_ends() {
        let may_be_text = |source| {
            let mut tags = Tags::new(source);
            std::iter::from_fn(|| tags.next().map(|tag| (tag.name, tags.may_be_text())))
                .filter_map(|(name, text)| text.then_some(name))
                .filter(|&name| name != "textarea")
                .collect::<Vec<_>>()
        };
        assert_eq!(may_be_text("<svg><textarea><a></textarea><b>"), ["a"]);
        assert_eq!(may_be_text("<svg><textarea><a><p><b></textarea>"), ["a"]);
        assert!(may_be_text("<svg><textarea><a>").is_empty());
        // Searching for each end tag once keeps this linear.
        let open = format!("<svg>{}", "<textarea>".repeat(100_000));
        assert!(may_be_text(&open).is_empty());
        let closed = format!("{open}</textarea>");
        assert!(may_be_text(&closed).is_empty());
    }

    #[test]
    fn raw_text_is_markup_in_svg_and_math_but_not_where_they_hold_html() {
        for (source, found) in [
            ("<svg><style><a>", &["svg", "style", "a"][..]),
            ("<svg><title><a>", &["svg", "title", "a"]),
            ("<svg><desc><style><a>", &["svg", "desc", "style"]),
            ("<math><mi><style><a>", &["math", "mi", "style"]),
            ("<svg><p><style><a>", &["svg", "p", "style"]),
            ("<svg></svg><style><a>", &["svg", "/svg", "style"]),
            (
                "<math><annotation-xml><style><a>",
                &["math", "annotation-xml", "style", "a"],
            ),
            (
                "<math><annotation-xml encoding='text/HTML'><style><a>",
                &["math", "annotation-xml", "style"],
            ),
        ] {
            assert_eq!(names(source), found, "{source:?}");
        }
    }

    #[test]
    fn splice_borrows_until_something_is_replaced() {
        assert!(matches!(Splice::new("abc").finish(), Cow::Borrowed("abc")));
        let mut splice = Splice::new("abc");
        splice.replace(1..1, "x-");
        splice.replace(2..3, "y");
        assert_eq!(splice.finish(), "ax-by");
    }
}
