//! Feed values as text for reading: markup removed, control characters dropped, lengths capped.

use feedparser_rs::util::sanitize::{decode_entities, strip_tags};
use feedparser_rs::{Content, Entry, ParsedFeed, TextConstruct, TextType};

/// Whether a value is shown as it is or has markup to remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    Plain,
    Html,
}

impl From<TextType> for Markup {
    fn from(kind: TextType) -> Self {
        match kind {
            TextType::Text => Self::Plain,
            TextType::Html | TextType::Xhtml => Self::Html,
        }
    }
}

fn content_markup(content: &Content) -> Markup {
    let plain = content
        .content_type
        .as_ref()
        .is_some_and(|mime| mime.as_str().eq_ignore_ascii_case("text/plain"));
    if plain { Markup::Plain } else { Markup::Html }
}

/// Block elements that sanitizing unwraps, losing the word boundary with them.
const DROPPED_BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "center",
    "details",
    "dialog",
    "dir",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "header",
    "hgroup",
    "legend",
    "main",
    "menu",
    "nav",
    "search",
    "section",
    "summary",
];

/// Elements whose content the HTML parser reads as text, so it holds no tags.
const RAW_TEXT: &[&str] = &[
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

/// Elements whose start tag makes the HTML parser leave `svg` and `math`, as that of a `font`
/// with a [`FONT_STYLES`] attribute does.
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

const FONT_STYLES: &[&str] = &["color", "face", "size"];

/// The [`RAW_TEXT`] elements that hold markup in `svg` and `math`.
const MARKUP_IN_FOREIGN: &[&str] = &["script", "style"];

/// A root of content that is not HTML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Foreign {
    Svg,
    Math,
}

impl Foreign {
    fn of(name: &str) -> Option<Self> {
        [Self::Svg, Self::Math]
            .into_iter()
            .find(|root| name.eq_ignore_ascii_case(root.name()))
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Math => "math",
        }
    }

    /// Its elements that hold HTML, inside which no tag leaves it.
    const fn integration_points(self) -> &'static [&'static str] {
        match self {
            Self::Svg => &["desc", "foreignobject", "title"],
            Self::Math => &["annotation-xml", "mi", "mn", "mo", "ms", "mtext"],
        }
    }
}

fn is_one_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|other| name.eq_ignore_ascii_case(other))
}

/// Turns the [`DROPPED_BLOCKS`] of `feed` into `div`, which sanitizing keeps, in every value
/// that is shown. For a feed that is still to be sanitized.
pub fn keep_block_boundaries(feed: &mut ParsedFeed) {
    let meta = &mut feed.feed;
    blocks_to_divs_in_pair(&mut meta.title, meta.title_detail.as_mut());
    for entry in &mut feed.entries {
        blocks_to_divs_in_pair(&mut entry.title, entry.title_detail.as_mut());
        blocks_to_divs_in_pair(&mut entry.summary, entry.summary_detail.as_mut());
        for content in &mut entry.content {
            if content_markup(content) == Markup::Html {
                blocks_to_divs(&mut content.value);
            }
        }
    }
}

fn blocks_to_divs_in_pair(value: &mut Option<String>, detail: Option<&mut TextConstruct>) {
    if detail
        .as_ref()
        .is_some_and(|detail| Markup::from(detail.content_type) == Markup::Plain)
    {
        return;
    }
    for value in value
        .iter_mut()
        .chain(detail.map(|detail| &mut detail.value))
    {
        blocks_to_divs(value);
    }
}

/// A start or end tag.
#[derive(Debug, Clone, Copy)]
struct Tag<'a> {
    closing: bool,
    name: &'a str,
    self_closing: bool,
    /// Whether an attribute is one of [`FONT_STYLES`].
    font_styled: bool,
}

impl Tag<'_> {
    /// Whether the HTML parser leaves `svg` and `math` at this tag.
    fn leaves_foreign(self) -> bool {
        if self.closing {
            is_one_of(self.name, &["br", "p"])
        } else if self.name.eq_ignore_ascii_case("font") {
            self.font_styled
        } else {
            is_one_of(self.name, BREAKOUT)
        }
    }
}

const fn is_name_end(c: char) -> bool {
    c.is_ascii_whitespace() || c == '/' || c == '>'
}

/// What the `<` at the start of `markup` begins: a tag if it is one, and the length of the
/// construct. `None` when it has no end, so the parser shows nothing from there on.
fn read_markup(markup: &str, foreign: bool) -> Option<(Option<Tag<'_>>, usize)> {
    let opaque = |len| Some((None, len));
    if markup.starts_with("<!--") {
        return opaque(comment_len(markup)?);
    }
    if foreign && markup.starts_with("<![CDATA[") {
        return opaque(markup.find("]]>")? + 3);
    }
    let after = markup.get(1..)?;
    let closing = after.starts_with('/');
    let name = after.trim_prefix('/');
    if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        let (tag, len) = read_tag(markup, closing)?;
        return Some((Some(tag), len));
    }
    if after.starts_with(['!', '?']) || (closing && !name.is_empty()) {
        return opaque(markup.find('>')? + 1);
    }
    opaque(1)
}

/// The length of the comment `markup` begins with: `<!-->` and `<!--->` are whole ones, and
/// `--!>` ends one too.
fn comment_len(markup: &str) -> Option<usize> {
    let body = markup.strip_prefix("<!--")?;
    let end = if body.starts_with('>') {
        0
    } else if body.starts_with("->") {
        1
    } else {
        body.match_indices('>').map(|(at, _)| at).find(|&at| {
            body.get(..at)
                .is_some_and(|head| head.ends_with("--") || head.ends_with("--!"))
        })?
    };
    Some("<!--".len() + end + 1)
}

/// Reads a tag as the HTML tokenizer does, so that a `>` in a quoted value does not end it and
/// a `/` in an unquoted one does not self-close it.
fn read_tag(markup: &str, closing: bool) -> Option<(Tag<'_>, usize)> {
    let start = 1 + usize::from(closing);
    let rest = markup.get(start..)?;
    let name = rest.get(..rest.find(is_name_end)?)?;
    let mut at = start + name.len();
    // Only after an attribute name does `=` start a value.
    let mut named = false;
    let mut name_start = None;
    let mut font_styled = false;
    loop {
        let byte = *markup.as_bytes().get(at)?;
        if byte.is_ascii_whitespace() || matches!(byte, b'/' | b'>') || (byte == b'=' && named) {
            if let Some(from) = name_start.take() {
                font_styled |= is_one_of(markup.get(from..at)?, FONT_STYLES);
            }
        } else {
            name_start.get_or_insert(at);
        }
        let tag = |self_closing, len| {
            let tag = Tag {
                closing,
                name,
                self_closing,
                font_styled,
            };
            Some((tag, len))
        };
        match byte {
            b'>' => return tag(false, at + 1),
            b'/' if markup.as_bytes().get(at + 1) == Some(&b'>') => return tag(true, at + 2),
            b'/' => named = false,
            b'=' if named => {
                at += value_len(markup.get(at + 1..)?)?;
                named = false;
            }
            byte => named |= !byte.is_ascii_whitespace(),
        }
        at += 1;
    }
}

/// The length of the attribute value `rest` begins with, the space before it included.
fn value_len(rest: &str) -> Option<usize> {
    let value = rest.trim_ascii_start();
    let len = match value.chars().next()? {
        quote @ ('"' | '\'') => value.get(1..)?.find(quote)? + 2,
        _ => value.find(|c: char| c.is_ascii_whitespace() || c == '>')?,
    };
    Some(rest.len() - value.len() + len)
}

/// Whether `text`, which follows a `</`, ends an element `name`.
fn ends_element(text: &str, name: &str) -> bool {
    text.split_at_checked(name.len())
        .is_some_and(|(head, tail)| {
            head.eq_ignore_ascii_case(name) && tail.starts_with(is_name_end)
        })
}

/// Where the first end tag of `name` starts.
fn find_end_tag(text: &str, name: &str) -> Option<usize> {
    text.match_indices("</").map(|(at, _)| at).find(|at| {
        text.get(at + 2..)
            .is_some_and(|rest| ends_element(rest, name))
    })
}

/// Where the last end tag of `name` starts.
fn rfind_end_tag(text: &str, name: &str) -> Option<usize> {
    text.rmatch_indices("</").map(|(at, _)| at).find(|at| {
        text.get(at + 2..)
            .is_some_and(|rest| ends_element(rest, name))
    })
}

/// An `svg` or `math` element that has not ended.
#[derive(Debug, Clone, Copy)]
struct Region {
    root: Foreign,
    /// Open elements of the root's name.
    depth: usize,
    /// Open integration points.
    integration: usize,
}

/// What to do with a tag.
#[derive(Debug, Clone, Copy)]
enum Action {
    Keep,
    Rename,
    /// Keep it and read no tag in the element's content.
    SkipContent,
}

/// What has been read of a value whose blocks are being renamed.
#[derive(Debug)]
struct Blocks {
    /// Renamed start tags not yet closed, by name in the order of [`DROPPED_BLOCKS`].
    open: [usize; DROPPED_BLOCKS.len()],
    region: Option<Region>,
    /// Whether an `svg` or `math` without an end tag was read, so `<style/>` may be whole.
    unended_foreign: bool,
    /// The [`MARKUP_IN_FOREIGN`] elements found to have no end tag further on.
    unended: [bool; MARKUP_IN_FOREIGN.len()],
    last_svg_end: Option<usize>,
    last_math_end: Option<usize>,
}

impl Blocks {
    fn new(value: &str) -> Self {
        Self {
            open: [0; DROPPED_BLOCKS.len()],
            region: None,
            unended_foreign: false,
            unended: [false; MARKUP_IN_FOREIGN.len()],
            last_svg_end: rfind_end_tag(value, Foreign::Svg.name()),
            last_math_end: rfind_end_tag(value, Foreign::Math.name()),
        }
    }

    /// Whether an element `name` may be one of an unended `svg` or `math`, not raw text.
    fn may_hold_markup(&self, name: &str) -> bool {
        self.unended_foreign && is_one_of(name, MARKUP_IN_FOREIGN)
    }

    /// Where the end tag of the raw text element `name` starts in `rest`, a suffix of the value
    /// that only gets shorter from call to call. A search that may be repeated and finds none is
    /// not made again, which keeps the walk linear.
    fn find_content_end(&mut self, rest: &str, name: &str) -> Option<usize> {
        let index = MARKUP_IN_FOREIGN
            .iter()
            .position(|other| name.eq_ignore_ascii_case(other));
        let unended = index.and_then(|index| self.unended.get_mut(index));
        if unended.as_deref() == Some(&true) {
            return None;
        }
        let end = find_end_tag(rest, name);
        if let Some(unended) = unended {
            *unended = end.is_none();
        }
        end
    }

    /// The action for the tag that starts at `at`.
    fn action(&mut self, tag: Tag<'_>, at: usize) -> Action {
        let Some(mut region) = self.region else {
            return self.html(tag, at);
        };
        let opens = !tag.closing && !tag.self_closing;
        let mut action = Action::Keep;
        if tag.name.eq_ignore_ascii_case(region.root.name()) {
            if tag.closing {
                region.depth -= 1;
            } else if opens {
                region.depth += 1;
            }
        } else if is_one_of(tag.name, region.root.integration_points()) {
            if tag.closing {
                region.integration = region.integration.saturating_sub(1);
            } else if opens {
                region.integration += 1;
            }
        } else if region.integration == 0 {
            if tag.leaves_foreign() {
                self.region = None;
                return self.html(tag, at);
            }
        } else if opens && is_one_of(tag.name, RAW_TEXT) {
            action = Action::SkipContent;
        }
        self.region = (region.depth > 0).then_some(region);
        action
    }

    /// The action for a tag in HTML content.
    fn html(&mut self, tag: Tag<'_>, at: usize) -> Action {
        let block = DROPPED_BLOCKS
            .iter()
            .position(|block| tag.name.eq_ignore_ascii_case(block));
        if let Some(open) = block.and_then(|block| self.open.get_mut(block)) {
            if !tag.closing {
                *open += 1;
            } else if *open > 0 {
                *open -= 1;
            } else {
                // A stray end tag stays as written: as `</div>` it would close a real one.
                return Action::Keep;
            }
            return Action::Rename;
        }
        if tag.closing {
            return Action::Keep;
        }
        if let Some(root) = Foreign::of(tag.name) {
            if !tag.self_closing {
                let last_end = match root {
                    Foreign::Svg => self.last_svg_end,
                    Foreign::Math => self.last_math_end,
                };
                if last_end.is_some_and(|end| end > at) {
                    self.region = Some(Region {
                        root,
                        depth: 1,
                        integration: 0,
                    });
                } else {
                    // Its blocks are renamed, as if the element were not there.
                    self.unended_foreign = true;
                }
            }
            return Action::Keep;
        }
        let whole = tag.self_closing && self.may_hold_markup(tag.name);
        if !whole && is_one_of(tag.name, RAW_TEXT) {
            Action::SkipContent
        } else {
            Action::Keep
        }
    }
}

/// Renames the tags of [`DROPPED_BLOCKS`] to `div` where the HTML parser reads them as HTML
/// tags: not in comments, [`RAW_TEXT`], `svg` or `math`.
///
/// Only a value with an end tag is touched: without one it may be a lookalike such as
/// `List<Address>`, which renaming would turn into markup.
fn blocks_to_divs(value: &mut String) {
    let has_end_tag = value
        .split("</")
        .skip(1)
        .any(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()));
    if !has_end_tag {
        return;
    }
    let mut blocks = Blocks::new(value);
    let mut out = String::with_capacity(value.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = value.get(at..).and_then(|rest| rest.find('<')) {
        let start = at + found;
        let in_region = blocks.region.is_some();
        let Some((tag, len)) = value
            .get(start..)
            .and_then(|markup| read_markup(markup, in_region))
        else {
            break;
        };
        at = start + len;
        let Some(tag) = tag else { continue };
        match blocks.action(tag, start) {
            Action::Keep => {}
            Action::Rename => {
                let name = start + 1 + usize::from(tag.closing);
                out.extend([value.get(copied..name).unwrap_or_default(), "div"]);
                copied = name + tag.name.len();
            }
            Action::SkipContent => {
                let end = value
                    .get(at..)
                    .and_then(|rest| blocks.find_content_end(rest, tag.name));
                match end {
                    Some(end) => at += end,
                    // In `svg` it is not raw text, so the end tags after it still count.
                    None if blocks.may_hold_markup(tag.name) => {}
                    None => break,
                }
            }
        }
    }
    out.push_str(value.get(copied..).unwrap_or_default());
    *value = out;
}

/// The body of an entry: the first non-empty content value, else the summary.
pub fn body(entry: &Entry) -> Option<(&str, Markup)> {
    let content = entry
        .content
        .iter()
        .find(|content| !content.value.is_empty())
        .map(|content| (content.value.as_str(), content_markup(content)));
    content.or_else(|| {
        let summary = entry.summary.as_deref().filter(|value| !value.is_empty())?;
        let markup = entry
            .summary_detail
            .as_ref()
            .map_or(Markup::Html, |detail| detail.content_type.into());
        Some((summary, markup))
    })
}

/// Drops control characters other than newline and tab, and [`is_invisible`] characters.
/// The Unicode line and paragraph separators become newlines.
pub fn clean(value: &str) -> String {
    value
        .chars()
        .filter_map(|c| match c {
            '\n' | '\t' => Some(c),
            '\u{2028}' | '\u{2029}' => Some('\n'),
            _ => (!c.is_control() && !is_invisible(c)).then_some(c),
        })
        .collect()
}

/// Characters that change what a value holds without showing: bidirectional controls, tag
/// characters, zero-width and filler characters, variation selectors. U+200C, U+200D,
/// U+FE0E and U+FE0F stay, since Persian, Indic scripts and emoji need them.
const fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{17b4}'
            | '\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0d}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// What a tag puts before itself, which `strip_tags` would otherwise lose.
#[derive(Debug, Clone, Copy)]
enum Separator {
    /// A newline, even at the start of a line.
    Break,
    /// A newline, unless the text is at the start of a line.
    Line,
    /// A space before the next word, unless whitespace comes first.
    Cell,
}

/// The separator of the tag `<...>`, opening or closing.
fn separator(tag: &str) -> Option<Separator> {
    let inner = tag.strip_prefix('<')?.trim_start_matches('/');
    let name = inner
        .split(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.as_str() {
        "br" => Some(Separator::Break),
        "td" | "th" => Some(Separator::Cell),
        "blockquote" | "caption" | "dd" | "div" | "dl" | "dt" | "h1" | "h2" | "h3" | "h4"
        | "h5" | "h6" | "hr" | "li" | "ol" | "p" | "pre" | "table" | "tbody" | "tfoot"
        | "thead" | "tr" | "ul" => Some(Separator::Line),
        _ => None,
    }
}

/// Where the text written so far ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tail {
    /// Nothing but whitespace since the last newline.
    LineStart,
    Space,
    Word,
    /// A word and then a cell tag.
    Cell,
}

impl Tail {
    fn after(self, text: &str) -> Self {
        text.chars().fold(self, |tail, c| match c {
            '\n' => Self::LineStart,
            c if !c.is_whitespace() => Self::Word,
            _ if tail == Self::LineStart => Self::LineStart,
            _ => Self::Space,
        })
    }
}

/// Adds newlines and spaces before the tags that separate words. Before, not after, since the
/// HTML parser drops a newline that follows `<pre>`.
fn with_separators(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut tail = Tail::LineStart;
    for chunk in html.split_inclusive('>') {
        let tag_start = chunk.ends_with('>').then(|| chunk.rfind('<')).flatten();
        let (text, tag) = chunk.split_at(tag_start.unwrap_or(chunk.len()));
        // Decided at the next word: the source may have its own space after the tag.
        if tail == Tail::Cell && text.starts_with(|c: char| !c.is_whitespace()) {
            out.push(' ');
        }
        out.push_str(text);
        tail = tail.after(text);
        match (separator(tag), tail) {
            (Some(Separator::Break), _)
            | (Some(Separator::Line), Tail::Space | Tail::Word | Tail::Cell) => {
                out.push('\n');
                tail = Tail::LineStart;
            }
            (Some(Separator::Cell), Tail::Word) => tail = Tail::Cell,
            _ => {}
        }
        out.push_str(tag);
    }
    out
}

/// Trims line ends and collapses runs of blank lines, with none at either end.
fn collapse_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = false;
    for line in text.lines().map(str::trim_end) {
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        if blank {
            out.push('\n');
            blank = false;
        }
        out.push_str(line);
    }
    out
}

/// `value` as text. The result may contain `<`: it is for reading, not for markup.
pub fn plain_text(value: &str, markup: Markup) -> String {
    let text = match markup {
        Markup::Plain => value.to_string(),
        Markup::Html => decode_entities(&strip_tags(&with_separators(value))),
    };
    collapse_blank_lines(&clean(&text))
}

/// A title as one line, `None` when nothing is left.
pub fn title_line(value: Option<&str>, detail: Option<&TextConstruct>) -> Option<String> {
    let markup = detail.map_or(Markup::Html, |detail| detail.content_type.into());
    let text = plain_text(value?, markup);
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

/// `value` cut to `max_chars` characters, the last of them `…` when something was cut.
pub fn cut(value: String, max_chars: usize) -> String {
    if value.chars().nth(max_chars).is_none() {
        return value;
    }
    let mut cut: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_become_lines_and_entities_are_decoded() {
        let html = "<p>a</p><p>b &amp; c</p>";
        assert_eq!(plain_text(html, Markup::Html), "a\nb & c");
        assert_eq!(plain_text("a<br>b<BR/>c", Markup::Html), "a\nb\nc");
        assert_eq!(plain_text("<b>a</b><i>b</i>", Markup::Html), "ab");
        assert_eq!(
            plain_text("<ul>\n<li>x</li>\n\n\n<li>y</li>\n</ul>", Markup::Html),
            "x\n\ny"
        );
    }

    #[test]
    fn words_are_separated_at_block_starts_and_cells() {
        for (html, text) in [
            ("a<p>b</p>c", "a\nb\nc"),
            ("a\n<p>b", "a\nb"),
            ("a <p>b", "a\nb"),
            ("<p>a</p> \n<p>b</p>", "a\n\nb"),
            ("a<hr/>b<DIV class='x'>c", "a\nb\nc"),
            ("a<pre>b</pre>", "a\nb"),
            ("<tr><td>a</td><td></td><td>b</td></tr>", "a b"),
            ("<tr><th>a </th><td>b</td></tr>", "a b"),
            ("<tr><td>a</td> <td>b</td></tr>", "a b"),
            ("<tr><td>a</td><td> b</td></tr>", "a b"),
            ("<td>a</td><td><b>b</b></td>c", "a b c"),
            ("x<br><br>y", "x\n\ny"),
        ] {
            assert_eq!(plain_text(html, Markup::Html), text, "{html:?}");
        }
    }

    #[test]
    fn dropped_blocks_become_divs_outside_raw_text() {
        for (html, renamed) in [
            ("<Section a='1'>x</SECTION >", "<div a='1'>x</div >"),
            ("<nav/><sections></sections>", "<div/><sections></sections>"),
            (
                "<xmp></nav></xmp><nav></nav>",
                "<xmp></nav></xmp><div></div>",
            ),
            ("<textarea><main></main>", "<textarea><main></main>"),
            ("List<Address> and </ 3", "List<Address> and </ 3"),
        ] {
            assert_eq!(renamed_blocks(html), renamed, "{html:?}");
        }
    }

    fn renamed_blocks(html: &str) -> String {
        let mut value = html.to_string();
        blocks_to_divs(&mut value);
        value
    }

    /// Whether the `<nav>` at the end of `prefix` is renamed.
    fn renames_after(prefix: &str) -> bool {
        renamed_blocks(&format!("{prefix}<nav></nav>")).ends_with("<div></div>")
    }

    #[test]
    fn comments_attributes_and_raw_bodies_open_nothing() {
        for prefix in [
            "<!-- <textarea> -->",
            "<!--><i></i>",
            "<!---><i></i>",
            "<!-- <textarea> --!>",
            "<!DOCTYPE <textarea>",
            "<?x <textarea>",
            "</ <textarea>",
            "<a title='> <textarea>'>x</a>",
            "<a b=\"<textarea>\">x</a>",
            "<script>'<textarea>'</script>",
            "<STYLE>/* <textarea> </styles> */</style >",
            "<script/>'<nav>'</script>",
        ] {
            assert!(renames_after(prefix), "{prefix:?}");
        }
    }

    #[test]
    fn nothing_is_renamed_after_markup_without_an_end() {
        for prefix in ["</i><!-- ", "</i><a title='", "</i><script>"] {
            assert!(!renames_after(prefix), "{prefix:?}");
        }
    }

    #[test]
    fn an_unended_style_in_an_unended_svg_hides_no_end_tag() {
        for name in ["style", "script"] {
            assert_eq!(
                renamed_blocks(&format!("<article>a<svg><{name}>b</article> tail")),
                format!("<div>a<svg><{name}>b</div> tail")
            );
        }
    }

    #[test]
    fn a_missing_end_tag_is_searched_for_once() {
        let value = format!("<svg></x>{}", "<style><script>".repeat(20_000));
        let start = std::time::Instant::now();
        assert_eq!(renamed_blocks(&value), value);
        let elapsed = start.elapsed();
        assert!(elapsed < std::time::Duration::from_secs(5), "{elapsed:?}");
    }

    #[test]
    fn a_stray_end_tag_keeps_its_name() {
        assert_eq!(
            renamed_blocks("</nav><main></nav></main></main>"),
            "</nav><div></nav></div></main>"
        );
    }

    #[test]
    fn only_some_tags_leave_foreign_content() {
        for tag in [
            "</b>",
            "</div>",
            "<font>",
            "<font id=color>",
            "<font a='size'>",
            "</font color=red>",
        ] {
            let html = format!("<svg>{tag}<nav></nav></svg>");
            assert_eq!(renamed_blocks(&html), html);
        }
        for tag in [
            "</p>",
            "</BR>",
            "<font color=red>",
            "<font id=x FACE = 'y'>",
            "<font/size>",
        ] {
            let html = format!("<svg>{tag}<nav></nav></svg>");
            assert!(renamed_blocks(&html).contains("<div></div>"), "{html:?}");
        }
    }

    #[test]
    fn foreign_content_keeps_its_names_until_it_is_left() {
        for (html, renamed) in [
            ("<svg><nav></nav></svg>", "<svg><nav></nav></svg>"),
            (
                "<svg width=1/><nav></nav></svg>",
                "<svg width=1/><nav></nav></svg>",
            ),
            (
                "<svg width='1'/><nav></nav></svg>",
                "<svg width='1'/><div></div></svg>",
            ),
            (
                "<math><svg></svg><nav></nav></math>",
                "<math><svg></svg><nav></nav></math>",
            ),
            (
                "<svg><svg></svg><nav></nav></svg>",
                "<svg><svg></svg><nav></nav></svg>",
            ),
            ("<svg><p><nav></nav></svg>", "<svg><p><div></div></svg>"),
            ("<svg><center></center></svg>", "<svg><div></div></svg>"),
            (
                "<svg><title><p></p></title><nav></nav></svg>",
                "<svg><title><p></p></title><nav></nav></svg>",
            ),
            (
                "<math><mi><b></b></mi><nav></nav></math>",
                "<math><mi><b></b></mi><nav></nav></math>",
            ),
            (
                "<svg><![CDATA[</svg>]]><nav></nav></svg>",
                "<svg><![CDATA[</svg>]]><nav></nav></svg>",
            ),
        ] {
            assert_eq!(renamed_blocks(html), renamed, "{html:?}");
        }
        assert!(renames_after("<svg></svg>"));
        assert!(renames_after("<svg></svg><style/>'<nav>'</style>"));
        assert!(renames_after("<svg><style/><i></i>"));
        assert!(renames_after("<svg><mi><p></p></mi></svg>"));
    }

    #[test]
    fn plain_titles_and_summaries_keep_their_block_tags() {
        let value = "<section>a</section>";
        let mut entry = Entry::default();
        entry.title = Some(value.to_string());
        entry.title_detail = Some(TextConstruct::text(value));
        entry.summary = Some(value.to_string());
        entry.summary_detail = Some(TextConstruct::text(value));
        let mut feed = ParsedFeed::new();
        feed.feed.title = Some(value.to_string());
        feed.feed.title_detail = Some(TextConstruct::text(value));
        feed.entries.push(entry);

        keep_block_boundaries(&mut feed);

        let entry = &feed.entries[0];
        for (value_kept, detail) in [
            (&feed.feed.title, &feed.feed.title_detail),
            (&entry.title, &entry.title_detail),
            (&entry.summary, &entry.summary_detail),
        ] {
            assert_eq!(value_kept.as_deref(), Some(value));
            assert_eq!(detail.as_ref().map(|d| d.value.as_str()), Some(value));
        }
    }

    #[test]
    fn plain_values_are_kept_as_written() {
        let value = "<b>x</b> &amp;";
        assert_eq!(plain_text(value, Markup::Plain), value);
    }

    #[test]
    fn control_and_override_characters_are_dropped() {
        assert_eq!(clean("a\u{1b}[31m\u{9b}b\u{202e}c\r\n\td"), "a[31mbc\n\td");
    }

    #[test]
    fn invisible_characters_are_dropped() {
        let hidden = "a\u{e0001}\u{e0069}\u{e007f}\u{200b}\u{2060}\u{feff}\u{ad}\u{fe01}\u{e0100}b";
        assert_eq!(clean(hidden), "ab");
        assert_eq!(clean("a\u{2028}b"), "a\nb");
        let kept = "\u{645}\u{200c}\u{647} \u{1f468}\u{200d}\u{1f469} \u{2764}\u{fe0f}";
        assert_eq!(clean(kept), kept);
    }

    #[test]
    fn a_title_is_one_line() {
        assert_eq!(
            title_line(Some("<p>a</p><p>b</p>"), None),
            Some("a b".to_string())
        );
        assert_eq!(title_line(Some("<br>"), None), None);
        assert_eq!(title_line(None, None), None);
    }

    #[test]
    fn cuts_fall_on_character_boundaries() {
        assert_eq!(cut("éé".to_string(), 2), "éé");
        assert_eq!(cut("ééé".to_string(), 2), "é…");
    }

    #[test]
    fn content_comes_before_the_summary() {
        let mut entry = Entry::default();
        entry.summary = Some("summary".to_string());
        assert_eq!(body(&entry), Some(("summary", Markup::Html)));
        entry.content = vec![feedparser_rs::Content::plain("content")];
        assert_eq!(body(&entry), Some(("content", Markup::Plain)));
    }
}
