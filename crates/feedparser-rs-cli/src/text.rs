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

/// Elements whose content a browser reads as text, so a tag inside one is shown.
const RAW_TEXT: &[&str] = &[
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "textarea",
    "title",
    "xmp",
];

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

/// Renames the tags of [`DROPPED_BLOCKS`] to `div`, except inside [`RAW_TEXT`].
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
    // Every piece but the first follows a `<`, so no name is read twice.
    let mut pieces = value.split('<');
    let mut out = String::with_capacity(value.len());
    out.push_str(pieces.next().unwrap_or_default());
    let mut raw_text = None;
    for piece in pieces {
        let (slash, rest) = piece
            .strip_prefix('/')
            .map_or(("", piece), |rest| ("/", rest));
        let len = rest
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
            .unwrap_or(rest.len());
        let (mut name, tail) = rest.split_at_checked(len).unwrap_or((rest, ""));
        let is_named = |element: &&str| name.eq_ignore_ascii_case(element);
        if let Some(element) = raw_text {
            if !slash.is_empty() && is_named(&element) {
                raw_text = None;
            }
        } else if DROPPED_BLOCKS.iter().any(is_named) {
            name = "div";
        } else if slash.is_empty() {
            raw_text = RAW_TEXT.iter().copied().find(is_named);
        }
        out.extend(["<", slash, name, tail]);
    }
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
            let mut value = html.to_string();
            blocks_to_divs(&mut value);
            assert_eq!(value, renamed, "{html:?}");
        }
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
