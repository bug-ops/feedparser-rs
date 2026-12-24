//! Bounds on start and end tags, checked before html5ever reads a fragment.
//!
//! The tokenizer compares each attribute name with every earlier one on the tag, and each
//! `<html>` start tag makes the tree builder collect the names of all attributes of the root,
//! so both the attributes of one tag and the number of `<html>` tags are bounded.

/// Attributes one tag may hold, duplicates included.
const MAX_ATTRIBUTES_PER_TAG: usize = 1024;

/// `<html>` start tags a fragment may hold.
const MAX_HTML_TAGS: usize = 16;

/// Whether every tag of `input` is within the bounds.
pub(super) fn within_tag_bounds(input: &str) -> bool {
    html_tags_within(input, MAX_HTML_TAGS)
        && attributes_within(input.as_bytes(), MAX_ATTRIBUTES_PER_TAG)
}

/// Whether `input` holds at most `bound` `<html>` start tags, wherever they stand.
fn html_tags_within(input: &str, bound: usize) -> bool {
    input
        .match_indices('<')
        .filter(|&(at, _)| {
            matches!(
                input.as_bytes()[at + 1..].first_chunk::<5>(),
                Some([name @ .., after])
                    if name.eq_ignore_ascii_case(b"html")
                        && (after.is_ascii_whitespace() || matches!(after, b'/' | b'>'))
            )
        })
        .nth(bound)
        .is_none()
}

/// The tokenizer states inside a tag that decide where the next attribute starts.
#[derive(Debug, Clone, Copy)]
enum State {
    TagName,
    BeforeName,
    Name,
    AfterName,
    BeforeValue,
    DoubleQuoted,
    SingleQuoted,
    Unquoted,
}

/// What one byte does to a tag.
enum Step {
    To(State),
    NewAttribute,
    TagEnd,
}

impl State {
    /// Every state, in discriminant order.
    const ALL: [Self; 8] = [
        Self::TagName,
        Self::BeforeName,
        Self::Name,
        Self::AfterName,
        Self::BeforeValue,
        Self::DoubleQuoted,
        Self::SingleQuoted,
        Self::Unquoted,
    ];

    const fn step(self, byte: u8) -> Step {
        let space = byte.is_ascii_whitespace();
        Step::To(match self {
            Self::DoubleQuoted => {
                if byte == b'"' {
                    Self::BeforeName
                } else {
                    self
                }
            }
            Self::SingleQuoted => {
                if byte == b'\'' {
                    Self::BeforeName
                } else {
                    self
                }
            }
            _ if byte == b'>' => return Step::TagEnd,
            Self::BeforeValue => match byte {
                b'"' => Self::DoubleQuoted,
                b'\'' => Self::SingleQuoted,
                _ if space => self,
                _ => Self::Unquoted,
            },
            Self::Unquoted => {
                if space {
                    Self::BeforeName
                } else {
                    self
                }
            }
            _ if byte == b'/' => Self::BeforeName,
            Self::Name | Self::AfterName if byte == b'=' => Self::BeforeValue,
            Self::TagName | Self::BeforeName if space => Self::BeforeName,
            Self::Name | Self::AfterName if space => Self::AfterName,
            Self::TagName | Self::Name => self,
            Self::BeforeName | Self::AfterName => return Step::NewAttribute,
        })
    }
}

/// Whether no tag of `input` holds more than `bound` attributes.
///
/// Which `<` opens a tag depends on the tree builder (comments, raw text), so every `<` or `</`
/// before an ASCII letter is followed as a tag, all of them at once: one count per tokenizer
/// state, the larger one winning where two meet. The count is therefore never below that of the
/// tags html5ever reads, and the pass is linear.
fn attributes_within(input: &[u8], bound: usize) -> bool {
    // Each attribute takes a byte of its own to set it apart from what came before.
    let separators = input
        .iter()
        .filter(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'"' | b'\''))
        .count();
    if separators <= bound {
        return true;
    }
    let mut tags = Tags::default();
    let mut previous = [0u8; 2];
    let mut after_plain = false;
    for &byte in input {
        let plain = !is_delimiter(byte);
        // One plain byte brings every state to one that further plain bytes leave unchanged.
        if !(plain && after_plain) {
            if tags.live != 0 {
                let Some(next) = tags.after(byte, bound) else {
                    return false;
                };
                tags = next;
            }
            if byte.is_ascii_alphabetic() && (previous[1] == b'<' || previous == *b"</") {
                tags.follow(State::TagName, 0);
            }
        }
        after_plain = plain;
        previous = [previous[1], byte];
    }
    true
}

/// Whether `byte` can end a tokenizer state or open a tag.
const fn is_delimiter(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'<' | b'>' | b'/' | b'=' | b'"' | b'\'')
}

/// The possible tags being read, merged by tokenizer state.
#[derive(Default)]
struct Tags {
    /// Bit `n` is set while a tag is in the state with discriminant `n`.
    live: u8,
    /// The most attributes of a tag in each live state.
    counts: [usize; State::ALL.len()],
}

impl Tags {
    /// Adds a tag in `state` with `count` attributes, the larger count winning.
    const fn follow(&mut self, state: State, count: usize) {
        let (at, bit) = (state as usize, 1 << state as u8);
        if self.live & bit == 0 || self.counts[at] < count {
            self.counts[at] = count;
        }
        self.live |= bit;
    }

    /// The tags after `byte`, or `None` once one passes `bound` attributes.
    fn after(&self, byte: u8, bound: usize) -> Option<Self> {
        let mut next = Self::default();
        let mut live = self.live;
        while live != 0 {
            let at = live.trailing_zeros() as usize;
            live &= live - 1;
            let (state, count) = (State::ALL[at], self.counts[at]);
            match state.step(byte) {
                Step::To(state) => next.follow(state, count),
                Step::NewAttribute if count == bound => return None,
                Step::NewAttribute => next.follow(State::Name, count + 1),
                Step::TagEnd => {}
            }
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use html5ever::tendril::StrTendril;
    use html5ever::tokenizer::{
        BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts, states,
    };
    use proptest::prelude::*;
    use std::cell::Cell;

    /// The most attributes on any tag the tokenizer emits.
    struct MostAttributes(Cell<usize>);

    impl TokenSink for MostAttributes {
        type Handle = ();

        fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
            if let Token::TagToken(tag) = token {
                self.0.set(self.0.get().max(tag.attrs.len()));
            }
            TokenSinkResult::Continue
        }
    }

    fn tokenized(input: &str, start: Option<(states::State, &str)>) -> usize {
        let opts = TokenizerOpts {
            initial_state: start.map(|(state, _)| state),
            last_start_tag_name: start.map(|(_, name)| name.to_string()),
            ..TokenizerOpts::default()
        };
        let tokenizer = Tokenizer::new(MostAttributes(Cell::new(0)), opts);
        let buffer = BufferQueue::default();
        buffer.push_back(StrTendril::from_slice(input));
        let _ = tokenizer.feed(&buffer);
        tokenizer.end();
        tokenizer.sink.0.get()
    }

    /// Whether the count never falls below what the tokenizer finds, from any start state.
    fn never_below_the_tokenizer(input: &str) -> bool {
        [
            None,
            Some((states::RawData(states::Rcdata), "textarea")),
            Some((states::RawData(states::Rcdata), "title")),
            Some((states::RawData(states::Rawtext), "style")),
            Some((states::RawData(states::ScriptData), "script")),
        ]
        .into_iter()
        .all(|start| {
            let real = tokenized(input, start);
            real == 0 || !attributes_within(input.as_bytes(), real - 1)
        })
    }

    const FRAGMENTS: &[&str] = &[
        "<",
        "</",
        "<!--",
        "-->",
        "--!>",
        "<!",
        "<?",
        ">",
        "/",
        "=",
        "\"",
        "'",
        " ",
        "\n",
        "\r",
        "\t",
        "\x0c",
        "\0",
        "&",
        "&amp;",
        "&#",
        "é",
        "a",
        "b",
        "<p",
        "<p ",
        "</p ",
        "<textarea>",
        "</textarea ",
        "<title>",
        "</title/",
        "<script>",
        "</script ",
        "<style>",
        "<svg>",
        "<![CDATA[",
        "]]>",
        "a=",
        "a=\"",
        "b='",
        "c=d",
        "<plaintext>",
        "<!--<script>",
        "x",
        "1",
        "\u{feff}",
    ];

    /// Fragments, many followed by a fresh name so that attributes stay distinct.
    fn soup() -> impl Strategy<Value = String> {
        let part = (proptest::sample::select(FRAGMENTS), any::<bool>());
        proptest::collection::vec(part, 0..30).prop_map(|parts| {
            parts
                .into_iter()
                .enumerate()
                .map(|(i, (fragment, named))| {
                    if named {
                        format!("{fragment} z{i}")
                    } else {
                        fragment.to_string()
                    }
                })
                .collect()
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16_384))]

        #[test]
        fn attribute_count_is_never_below_the_tokenizer(input in soup()) {
            prop_assert!(never_below_the_tokenizer(&input));
        }
    }

    #[test]
    fn states_are_listed_in_discriminant_order() {
        for (at, state) in State::ALL.into_iter().enumerate() {
            assert_eq!(state as usize, at, "{state:?}");
        }
    }

    #[test]
    fn attributes_are_counted_per_tag_up_to_the_bound() {
        for (input, attributes) in [
            ("<p a b c>", 3),
            ("<p a='1'b=\"2\"c=3>", 3),
            ("<p/a/b/c>", 3),
            ("<p a = '> <' b>", 2),
            ("</p a b>", 2),
            ("<p a b", 2),
            ("<p a a a>", 3),
            ("<p a><p b><p c>", 1),
            ("<!-- <p a b> -->", 2),
            ("<p title='<q a b c>'>", 3),
        ] {
            assert!(attributes_within(input.as_bytes(), attributes), "{input}");
            assert!(
                !attributes_within(input.as_bytes(), attributes - 1),
                "{input}"
            );
        }
    }

    #[test]
    fn text_without_tags_has_no_attributes() {
        for input in [
            "a b c d",
            "1 < 2 a b c",
            "<3 a b c",
            "< p a b c",
            "<> a b c",
        ] {
            assert!(attributes_within(input.as_bytes(), 0), "{input}");
        }
    }

    #[test]
    fn root_tags_are_counted_in_any_case_and_form() {
        let input = "<html><HTML a><hTmL/><html\n><htmlx></html><html";
        assert!(html_tags_within(input, 4));
        assert!(!html_tags_within(input, 3));
    }
}
