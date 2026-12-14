//! #716: a `<` in plain text is not markup, and INV-716 holds for whatever stays plain.

use feedparser_rs::{Result, TextType, parse};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, Doctype, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use proptest::prelude::*;
use std::cell::RefCell;

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The type and value of an RSS item title holding `value`.
fn typed_title(value: &str) -> Result<(Option<TextType>, Option<String>)> {
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><title>{}</title></item></channel></rss>",
        escape(value)
    );
    let mut feed = parse(xml.as_bytes())?;
    let entry = feed.entries.remove(0);
    Ok((entry.title_detail.map(|d| d.content_type), entry.title))
}

fn assert_plain(value: &str) -> Result<()> {
    assert_eq!(
        typed_title(value)?,
        (Some(TextType::Text), Some(value.to_owned())),
        "{value}"
    );
    Ok(())
}

fn assert_html(value: &str) -> Result<()> {
    assert_eq!(typed_title(value)?.0, Some(TextType::Html), "{value}");
    Ok(())
}

macro_rules! cases {
    ($check:ident: $($name:ident => $value:expr,)*) => {$(
        #[test]
        fn $name() -> Result<()> {
            $check($value)
        }
    )*};
}

cases! { assert_plain:
    typing_generic_in_title_is_plain => "Vec<T> guide",
    typing_generic_in_prose_is_plain => "use Vec<T> here",
    typing_less_than_word_is_plain => "if a<b then",
    typing_two_parameter_generic_is_plain => "HashMap<K, V>",
    typing_wildcard_generic_is_plain => "List<?> api",
    typing_less_than_a_is_plain => "if b<a then",
    typing_hyphen_after_unclosed_name_is_plain => "if a<b-1 then",
    typing_hyphen_in_loop_bound_is_plain => "for i<n-1 do",
    typing_unclosed_img_is_plain => "x<img",
    typing_end_of_tag_with_digit_is_plain => "a</3>",
    typing_empty_end_tag_is_plain => "a </> b",
    typing_closed_known_name_u_is_plain => "Box<U> guide",
    typing_closed_known_name_a_is_plain => "use Option<A> here",
    typing_closed_known_name_p_is_plain => "Pin<P>",
    typing_closed_known_generic_fn_is_plain => "Fn<A>",
    typing_closed_known_generic_map_is_plain => "List<Map>",
    typing_closed_known_generic_data_is_plain => "Result<Data>",
}

cases! { assert_html:
    typing_bold_element_is_html => "<b>x</b>",
    typing_bare_line_break_is_html => "Line<br>x",
    typing_self_closed_line_break_is_html => "a<br/>b",
    typing_uppercase_line_break_is_html => "a<BR>b",
    typing_thematic_break_is_html => "a<hr>b",
    typing_word_break_opportunity_is_html => "a<Wbr>b",
    typing_unclosed_lowercase_paragraphs_are_html => "<p>a<p>b",
    typing_script_element_is_html => "<script>alert(1)</script>",
    typing_event_handler_is_html => "x <img src=x onerror=alert(1)>",
    typing_attribute_on_unknown_name_is_html => "<t a=1>",
    typing_unclosed_base_is_html => "<p>x <base",
    typing_unclosed_script_is_html => "a<script",
    typing_closed_custom_element_is_html => "<x-y>",
    typing_unterminated_bogus_end_tag_is_html => "I </3 it",
    typing_end_tag_opener_at_end_is_html => "a</",
    typing_unterminated_processing_instruction_is_html => "x <? y",
    typing_end_tag_is_html => "a </p b",
    typing_comment_opener_is_html => "a <!-- b",
    typing_closed_active_name_is_html => "Page<Title>",
    typing_equals_after_unclosed_opener_is_html => "if a<b then c=d",
}

#[test]
fn typing_issue_reproducer_keeps_description_and_is_not_bozo() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\"><channel><item><title>Vec&lt;T&gt; guide</title><description>use Vec&lt;T&gt; here</description></item></channel></rss>",
    )?;
    let entry = &feed.entries[0];
    assert_eq!(entry.summary.as_deref(), Some("use Vec<T> here"));
    assert_eq!(
        entry.summary_detail.as_ref().map(|d| d.content_type),
        Some(TextType::Text)
    );
    assert!(!feed.bozo);
    Ok(())
}

#[test]
fn typing_untyped_fields_keep_angle_brackets() -> Result<()> {
    let feed = parse(
        b"<rss version=\"2.0\" xmlns:media=\"http://search.yahoo.com/mrss/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><channel><item><media:title>Vec&lt;T&gt;</media:title><dc:rights>a&lt;b</dc:rights></item></channel></rss>",
    )?;
    let entry = &feed.entries[0];
    assert_eq!(entry.media_title.as_deref(), Some("Vec<T>"));
    assert_eq!(entry.dc_rights.as_deref(), Some("a<b"));
    Ok(())
}

// INV-716, checked on html5ever's bare tokenizer (it never switches state).

const MARK: &str = "zzMARKzz";
const SUFFIX: &str = "<a href=\"https://x.example/?q=zzMARKzz\" data-z=\"zzMARKzz\">t</a>";
const SUFFIX_VALUES: [&str; 2] = ["https://x.example/?q=zzMARKzz", "zzMARKzz"];

const ACTIVE: &[&str] = &[
    "script",
    "style",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "textarea",
    "title",
    "xmp",
    "template",
    "svg",
    "math",
    "frameset",
];
const ABSORBING_ONLY: &[&str] = &[
    "applet", "audio", "base", "button", "embed", "form", "frame", "input", "isindex", "link",
    "meta", "object", "portal", "source", "track", "video",
];

#[derive(Default)]
struct Sink {
    tags: RefCell<Vec<Tag>>,
    comments: RefCell<Vec<String>>,
    doctypes: RefCell<Vec<Doctype>>,
}

impl TokenSink for Sink {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) => self.tags.borrow_mut().push(tag),
            Token::CommentToken(text) => self.comments.borrow_mut().push(text.to_string()),
            Token::DoctypeToken(doctype) => self.doctypes.borrow_mut().push(doctype),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

fn tokenize(html: &str) -> Sink {
    let tokenizer = Tokenizer::new(Sink::default(), TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink
}

fn assert_inert_enough(value: &str) -> std::result::Result<(), TestCaseError> {
    let alone = tokenize(value).tags.into_inner();
    let full = tokenize(&format!("{value}{SUFFIX}"));
    let tags = full.tags.into_inner();

    for attr in tags.iter().flat_map(|t| &t.attrs) {
        let found: &str = &attr.value;
        prop_assert!(
            found.is_empty() || SUFFIX_VALUES.contains(&found),
            "clause 1: {value:?} supplied attribute value {found:?}"
        );
    }
    for tag in tags.iter().filter(|t| t.kind == TagKind::StartTag) {
        prop_assert!(!ACTIVE.contains(&&*tag.name), "clause 2: {value:?}");
    }
    // Tags past those of `value` alone take bytes of the suffix.
    for tag in tags.iter().skip(alone.len()) {
        prop_assert!(!ABSORBING_ONLY.contains(&&*tag.name), "clause 3: {value:?}");
    }
    for tag in alone.iter().filter(|t| t.kind == TagKind::StartTag) {
        prop_assert!(!tag.name.contains('-'), "clause 2 (custom): {value:?}");
    }
    let end_tags = tags.iter().filter(|t| t.kind == TagKind::EndTag);
    prop_assert!(
        end_tags.into_iter().all(|t| &*t.name == "a"),
        "clause 4 (end tag): {value:?}"
    );
    prop_assert!(
        !full.comments.borrow().iter().any(|c| c.contains(MARK)),
        "clause 4 (comment): {value:?}"
    );
    prop_assert!(full.doctypes.borrow().is_empty(), "clause 4: {value:?}");
    prop_assert!(!value.contains("<!"), "clause 4 (literal <!): {value:?}");
    prop_assert!(
        !value
            .as_bytes()
            .windows(3)
            .any(|w| w.starts_with(b"</") && w[2].is_ascii_alphabetic()),
        "clause 4 (literal end tag): {value:?}"
    );
    Ok(())
}

fn fragment() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "<", "<", "<", "</", "<?", "<!", "=", "-", ">", " ", "/", "?", "3", "\"", "'", "a", "b",
        "x", "p", "T", "img", "base", "script", "svg", "meta", "input", "video", "title", "Vec",
    ])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn typing_plain_values_satisfy_inv_716(parts in prop::collection::vec(fragment(), 1..8)) {
        let value = parts.concat().trim().to_owned();
        prop_assume!(!value.is_empty());
        let (content_type, title) =
            typed_title(&value).map_err(|e| TestCaseError::fail(e.to_string()))?;
        if content_type == Some(TextType::Text) {
            prop_assert_eq!(title.as_deref(), Some(value.as_str()));
            assert_inert_enough(&value)?;
        }
    }
}
