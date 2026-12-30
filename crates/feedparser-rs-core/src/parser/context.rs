//! Shared parse-context types.
//!
//! Bundles the XML event-loop plumbing (`XmlCtx`) and per-item/per-entry
//! parsing state (`EntryCtx`) that would otherwise be threaded as separate
//! parameters through every RSS/Atom/RSS 1.0 helper function, keeping their
//! signatures under clippy's `too_many_arguments` threshold.

use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};
use std::rc::Rc;

use quick_xml::{
    Reader,
    errors::SyntaxError,
    events::{BytesEnd, BytesRef, BytesStart, BytesText, Event},
};

use super::common::decode_entity;
use crate::ParserLimits;
use crate::error::fmt_xml_error;
use crate::types::ParsedFeed;
use crate::util::base_url::BaseUrlContext;

/// The XML reader of one document plus the defects met while reading it.
///
/// [`Self::read_event_into`] is the only way to read, so an unresolvable entity
/// sets bozo even in skipped content and the element depth stays exact.
///
/// The reader keeps its own stack of open element names and resynchronises on a
/// mismatched end tag: unclosed inner elements are closed with synthesized end
/// events, and an end tag that matches no open element is dropped. A parser therefore
/// always sees properly nested events and a stray tag cannot discard the enclosing item.
/// An end tag of the item container that items still follow is dropped too. That alone
/// is a defect only when the tag turns out to be surplus: items after `</channel>` in an
/// otherwise well-formed document are read without setting bozo.
///
/// It also checks XML well-formedness that quick-xml accepts silently (see [`Defect`])
/// and tracks the namespace declarations in scope.
pub struct XmlReader<'d> {
    inner: Reader<&'d [u8]>,
    /// The input `inner` was created over; error positions are relative to it.
    input: &'d [u8],
    /// Syntax errors already recovered from, to bound the recovery work.
    recovered: Vec<Discriminant<SyntaxError>>,
    /// Item names of the format; the second pass also closes unclosed elements before them.
    implied_ends: Option<ImpliedEnds<'d>>,
    /// An event held back, with its offset, while synthesized end events are emitted first.
    replay: Option<(Event<'static>, usize)>,
    /// The text that follows a split-off bare ampersand.
    pending_text: Option<String>,
    /// Whether a mismatched end tag forced a resynchronisation.
    resynced: bool,
    /// Names of the open elements, concatenated.
    names: String,
    /// End offset in `names` of each open element, outermost first; its length is the
    /// number of tracked levels, at most `max_tracked`.
    ends: Vec<usize>,
    /// Document offset of the start tag of each tracked level, parallel to `ends`.
    starts: Vec<usize>,
    /// Document offset of `input`, which moves forward on each restart.
    origin: usize,
    /// Namespaces declared on the root element, for [`ItemName::Namespace`].
    namespaces: HashMap<String, String>,
    scope: NamespaceStack,
    /// Level of an item container whose end tag was held back because items follow it.
    held_end: Option<usize>,
    seen_root: bool,
    lookout: ItemLookout,
    /// The elements that the first pass found left open.
    unclosed: Vec<usize>,
    /// Upper bound of `unclosed` and of `deep`, from [`evidence_cap`].
    max_evidence: usize,
    max_tracked: usize,
    /// Open elements nested deeper than `max_tracked`.
    untracked: usize,
    /// The outermost `max_evidence` of the untracked elements.
    deep: DeepStack,
    /// Synthesized end events still to emit for a resynchronisation.
    pending_ends: usize,
    /// Bit set of the [`Defect`]s recorded so far.
    defects: u16,
    /// The text limit that cut a field, for the [`Defect::TextTruncated`] reason.
    truncated_at: usize,
    xml_error: Option<String>,
    /// Entity references that could not be resolved so far.
    unresolved_entities: usize,
    /// Whether reading stopped at markup that cannot be recovered from.
    ended: bool,
}

/// A defect that makes the feed bozo, in the order its reason is preferred.
#[derive(Clone, Copy)]
enum Defect {
    MismatchedEndTag,
    TextTruncated,
    UnresolvedEntity,
    MissingXhtmlDiv,
    ExcessDepth,
    BareAmpersand,
    BareAmpersandInAttribute,
    UnclosedRoot,
    ContentAfterRoot,
    BrokenProlog,
    MarkupInTag,
    UndeclaredPrefix,
    ControlCharacter,
    CdataEndInText,
}

impl Defect {
    const BY_PRIORITY: [Self; 14] = [
        Self::MismatchedEndTag,
        Self::TextTruncated,
        Self::UnresolvedEntity,
        Self::MissingXhtmlDiv,
        Self::ExcessDepth,
        Self::BareAmpersand,
        Self::BareAmpersandInAttribute,
        Self::MarkupInTag,
        Self::ContentAfterRoot,
        Self::BrokenProlog,
        Self::UndeclaredPrefix,
        Self::ControlCharacter,
        Self::CdataEndInText,
        Self::UnclosedRoot,
    ];

    const fn bit(self) -> u16 {
        1 << self as u8
    }

    const fn reason(self) -> &'static str {
        match self {
            Self::MismatchedEndTag => "Mismatched or unmatched end tag",
            Self::TextTruncated => "Text field exceeds maximum length",
            Self::UnresolvedEntity => "Unresolvable entity in text",
            Self::MissingXhtmlDiv => "xhtml text construct without a div wrapper",
            Self::ExcessDepth => "XML nesting depth exceeds maximum",
            Self::BareAmpersand => "Bare ampersand in text",
            Self::BareAmpersandInAttribute => "Bare ampersand in attribute value",
            Self::UnclosedRoot => "Root element is not closed",
            Self::ContentAfterRoot => "Content after the root element",
            Self::BrokenProlog => "Text before the root element",
            Self::MarkupInTag => "'<' inside a tag or attribute value",
            Self::UndeclaredPrefix => "Undeclared namespace prefix",
            Self::ControlCharacter => "Character not allowed in XML",
            Self::CdataEndInText => "']]>' in text",
        }
    }
}

/// Names that scope the implied end tags before an item or entry.
///
/// An item start tag that arrives while elements other than `container` are open
/// closes them, because an item is always a direct child of its container. Below
/// another open item it closes them only if the first pass found that item and every
/// element above it left open; otherwise it may belong to foreign or xhtml content.
#[derive(Clone, Copy, Debug)]
pub struct ItemScope {
    /// Name of the item element (`item` or `entry`).
    pub item: &'static str,
    /// Which part of an element name must equal `item`.
    pub naming: ItemName,
    /// Local name of the outermost open element that holds the items (`channel`, `RDF`
    /// or `feed`), so a same-named element inside content is not mistaken for it.
    pub container: &'static str,
    /// Local name of the element that holds the items when no `container` is open
    /// (`rss`, for items written without a `<channel>`).
    pub fallback_container: Option<&'static str>,
    /// Local name of an element that is never closed implicitly (RSS 1.0 `channel`).
    pub barrier: Option<&'static str>,
}

/// How an element name is compared with the item name of a format.
///
/// It mirrors the dispatcher of each format, so the reader never treats as an item
/// an element that the parser would skip.
#[derive(Clone, Copy, Debug)]
pub enum ItemName {
    /// The whole qualified name, so `x:item` is not an item.
    Qualified,
    /// The part after the prefix, unless the root binds the prefix to a namespace
    /// outside this list: see [`XmlReader::names_item_in_scope`].
    Namespace(&'static [&'static str]),
}

/// Whether `name` is the item element `item` of a format whose namespace is one of `uris`.
///
/// An unprefixed name and a prefix that `resolve` does not know are accepted.
fn matches_item<'n>(
    name: &str,
    item: &str,
    uris: &[&str],
    resolve: impl FnOnce(&str) -> Option<&'n str>,
) -> bool {
    match name.split_once(':') {
        None => name == item,
        Some((prefix, local)) => {
            local == item
                && resolve(prefix)
                    .is_none_or(|uri| uris.iter().any(|known| same_namespace(uri, known)))
        }
    }
}

/// Namespace declarations of the open elements, innermost last.
#[derive(Default)]
struct NamespaceStack {
    /// Prefix (empty for the default namespace) to its URIs.
    bound: HashMap<String, Vec<String>>,
    /// Level and prefix of each declaration, in the order they were made.
    declared: Vec<(usize, String)>,
    /// The last event was an empty element, whose declarations end with it.
    ends_with_event: bool,
}

impl NamespaceStack {
    fn declare(&mut self, level: usize, prefix: &str, uri: &str) {
        self.bound
            .entry(prefix.to_owned())
            .or_default()
            .push(uri.to_owned());
        self.declared.push((level, prefix.to_owned()));
    }

    /// Drops the declarations made below `level`.
    fn close_below(&mut self, level: usize) {
        while let Some((_, prefix)) = self.declared.pop_if(|(at, _)| *at > level) {
            if let Some(uris) = self.bound.get_mut(&prefix) {
                uris.pop();
            }
        }
    }

    fn get(&self, prefix: &str) -> Option<&str> {
        self.bound.get(prefix)?.last().map(String::as_str)
    }
}

/// Elements nested beyond the tracked levels, indexed by name so that an end tag finds
/// its element in constant time and the elements left open can still be recorded.
#[derive(Default)]
struct DeepStack {
    /// Start tag offset and name of each element, outermost first.
    open: Vec<(usize, Rc<str>)>,
    /// Indexes into `open` of the elements of each name.
    by_name: HashMap<Rc<str>, Vec<usize>>,
    /// Indexes into `open` of the elements not known to be left open, ascending, so that
    /// asking whether there is any takes constant time.
    not_left_open: Vec<usize>,
}

impl DeepStack {
    const fn len(&self) -> usize {
        self.open.len()
    }

    fn push(&mut self, name: &str, at: usize, left_open: bool) {
        if !left_open {
            self.not_left_open.push(self.open.len());
        }
        let name = self
            .by_name
            .get_key_value(name)
            .map_or_else(|| Rc::from(name), |(known, _)| Rc::clone(known));
        self.by_name
            .entry(Rc::clone(&name))
            .or_default()
            .push(self.open.len());
        self.open.push((at, name));
    }

    fn truncate(&mut self, len: usize) {
        while self.not_left_open.pop_if(|i| *i >= len).is_some() {}
        while self.open.len() > len
            && let Some((_, name)) = self.open.pop()
        {
            if let Some(indexes) = self.by_name.get_mut(&name) {
                indexes.pop();
                if indexes.is_empty() {
                    self.by_name.remove(&name);
                }
            }
        }
    }

    /// Number of elements inside the innermost one called `name`.
    fn above(&self, name: &str) -> Option<usize> {
        let index = self.by_name.get(name)?.last()?;
        Some(self.open.len() - 1 - index)
    }
}

/// What the reader has learned about the items of the document.
#[derive(Default)]
struct ItemLookout {
    /// An item started below another open item, so a truncated end needs a second pass.
    nested: bool,
    next: NextItem,
}

/// A start tag that decides whether an end tag of the item container is stray.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Boundary {
    /// An item: it belongs to the container that is about to close.
    Item,
    /// Another container, which takes the items after it.
    Container,
}

/// Where the next [`Boundary`] after the last looked-ahead position is.
#[derive(Clone, Copy, Default)]
enum NextItem {
    #[default]
    Unknown,
    At(usize, Boundary),
    Absent,
}

/// The first start tag in `markup` that `classify` recognizes and its offset, outside
/// comments, CDATA sections and processing instructions.
fn find_boundary(
    markup: &[u8],
    classify: impl Fn(&str) -> Option<Boundary>,
) -> Option<(usize, Boundary)> {
    let mut at = 0;
    loop {
        at += markup.get(at..)?.iter().position(|&b| b == b'<')?;
        let tag = &markup[at..];
        let skipped: Option<(&[u8], &[u8])> = [
            (&b"<!--"[..], &b"-->"[..]),
            (b"<![CDATA[", b"]]>"),
            (b"<?", b"?>"),
        ]
        .into_iter()
        .find(|(open, _)| tag.starts_with(open));
        if let Some((open, close)) = skipped {
            let body = &tag[open.len()..];
            at += open.len() + body.windows(close.len()).position(|w| w == close)? + close.len();
            continue;
        }
        let name = tag[1..]
            .split(|&b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/' | b'<'))
            .next()
            .and_then(|name| std::str::from_utf8(name).ok());
        // A self-closing container takes no items, so it decides nothing.
        let self_closed = || {
            tag[1..]
                .iter()
                .position(|&b| matches!(b, b'>' | b'<'))
                .is_some_and(|end| tag[1..=end + 1].ends_with(b"/>"))
        };
        if let Some(boundary) = name
            .and_then(&classify)
            .filter(|&b| b == Boundary::Item || !self_closed())
        {
            return Some((at, boundary));
        }
        at += 1;
    }
}

/// Whether `text` holds a character that XML 1.0 disallows.
///
/// Runs on every text event, so it scans fixed chunks without an early exit inside
/// them, which the compiler vectorizes.
fn has_disallowed_char(text: &str) -> bool {
    let (chunks, rest) = text.as_bytes().as_chunks::<32>();
    let mut has_lead = false;
    for chunk in chunks {
        let (control, lead) = scan_bytes(chunk);
        if control {
            return true;
        }
        has_lead |= lead;
    }
    let (control, lead) = scan_bytes(rest);
    // 0xEF is the UTF-8 lead byte of both noncharacters.
    control || (has_lead | lead) && (text.contains('\u{FFFE}') || text.contains('\u{FFFF}'))
}

/// Whether `bytes` hold a disallowed control byte, and whether they hold 0xEF.
#[inline]
fn scan_bytes(bytes: &[u8]) -> (bool, bool) {
    // Accumulating integers, not bools, is what lets this loop vectorize.
    let (control, lead) = bytes.iter().fold((0u8, 0u8), |(control, lead), &b| {
        let disallowed = b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r');
        (control | u8::from(disallowed), lead | u8::from(b == 0xEF))
    });
    (control != 0, lead != 0)
}

/// Whether `text` holds the CDATA terminator, which XML forbids in text.
fn has_cdata_end(text: &str) -> bool {
    // Searching for the single `>` is much cheaper than for the three byte pattern.
    text.split_inclusive('>').any(|part| part.ends_with("]]>"))
}

/// Whether `text` may stand outside the root. A replacement character may too: it marks
/// damage that the decoder reports with a better reason.
fn is_xml_blank(text: &str) -> bool {
    text.chars()
        .all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{FEFF}' | '\u{FFFD}'))
}

const MIN_EVIDENCE: usize = 4096;
const MAX_EVIDENCE: usize = 1 << 20;
/// Room for each item and the elements it leaves open.
const EVIDENCE_PER_ENTRY: usize = 8;

/// Upper bound of the elements whose start a reader remembers for the recovery: it grows
/// with the number of items the caller accepts, and is capped to bound memory.
fn evidence_cap(limits: &ParserLimits) -> usize {
    limits
        .max_entries
        .saturating_mul(EVIDENCE_PER_ENTRY)
        .clamp(MIN_EVIDENCE, MAX_EVIDENCE)
}

/// The elements of one document that the first pass closed because they were left open.
///
/// Only [`XmlReader::into_resync`] builds one, and only after a resynchronisation.
#[derive(Debug)]
pub struct Resync {
    /// Sorted document offsets of their start tags.
    unclosed: Vec<usize>,
}

/// The item names of a format and, in the second pass, what the first one found left open.
#[derive(Clone, Copy, Debug)]
pub struct ImpliedEnds<'e> {
    scope: ItemScope,
    resync: Option<&'e Resync>,
}

/// Runs `pass` and, when it had to resynchronise, runs it again with implied end tags.
///
/// Implied end tags would change a well-formed document that carries an item-named
/// element inside foreign or xhtml content, so they are enabled only for a document
/// that is already broken, and the second result is kept only if it has more entries.
pub fn parse_with_implied_ends(
    scope: ItemScope,
    mut pass: impl FnMut(Option<ImpliedEnds<'_>>) -> (ParsedFeed, Option<Resync>),
) -> ParsedFeed {
    parse_with_late_base(scope, |implied, _| {
        let (feed, resync) = pass(implied);
        (feed, resync, None)
    })
}

/// [`parse_with_implied_ends`] for a format whose document can declare a base after some of
/// what it applies to.
///
/// `pass` also reports such a base. The pass that is kept then runs once more with it as
/// its second argument, so there are at most three passes.
pub fn parse_with_late_base(
    scope: ItemScope,
    mut pass: impl FnMut(
        Option<ImpliedEnds<'_>>,
        Option<&str>,
    ) -> (ParsedFeed, Option<Resync>, Option<String>),
) -> ParsedFeed {
    let implied = |resync| Some(ImpliedEnds { scope, resync });
    let (first, resync, first_base) = pass(implied(None), None);
    let second = resync.as_ref().and_then(|resync| {
        let (second, _, base) = pass(implied(Some(resync)), None);
        (second.entries.len() > first.entries.len()).then_some((second, base))
    });
    // Replaced results are dropped before the next pass, so they do not add to its peak memory.
    let (kept, late_base, resync) = match second {
        Some((second, base)) => {
            drop(first);
            (second, base, resync.as_ref())
        }
        None => (first, first_base, None),
    };
    let Some(base) = late_base else {
        return kept;
    };
    drop(kept);
    pass(implied(resync), Some(&base)).0
}

/// Compares namespace URIs as feeds misspell them: scheme `http` or `https`, with or
/// without the trailing slash.
pub(super) fn same_namespace(found: &str, known: &str) -> bool {
    fn key(uri: &str) -> &str {
        let uri = uri.trim().trim_end_matches('/');
        uri.strip_prefix("http://")
            .or_else(|| uri.strip_prefix("https://"))
            .unwrap_or(uri)
    }
    key(found).eq_ignore_ascii_case(key(known))
}

/// Whether `name` can stand between `&` and `;` of an entity or character reference.
fn is_reference_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '#' | '_' | '-' | '.' | ':'))
}

fn local_name(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

impl<'d> XmlReader<'d> {
    /// Creates a reader over `data` tracking as many levels as the default nesting limit.
    #[cfg(test)]
    pub fn new(data: &'d [u8]) -> Self {
        Self::with_limits(data, &ParserLimits::default())
    }

    /// Creates a reader over `data` tracking `limits.max_nesting_depth` levels.
    pub fn with_limits(data: &'d [u8], limits: &ParserLimits) -> Self {
        let mut inner = Reader::from_reader(data);
        let config = inner.config_mut();
        config.check_end_names = false;
        config.allow_unmatched_ends = true;
        config.allow_dangling_amp = true;
        Self {
            inner,
            input: data,
            recovered: Vec::new(),
            implied_ends: None,
            replay: None,
            pending_text: None,
            resynced: false,
            names: String::new(),
            ends: Vec::new(),
            starts: Vec::new(),
            origin: 0,
            namespaces: HashMap::new(),
            scope: NamespaceStack::default(),
            held_end: None,
            seen_root: false,
            lookout: ItemLookout::default(),
            unclosed: Vec::new(),
            max_evidence: evidence_cap(limits),
            max_tracked: limits.max_nesting_depth,
            untracked: 0,
            deep: DeepStack::default(),
            pending_ends: 0,
            defects: 0,
            truncated_at: 0,
            xml_error: None,
            unresolved_entities: 0,
            ended: false,
        }
    }

    /// Tells this reader the item names of the format; see [`parse_with_implied_ends`].
    #[must_use]
    pub const fn with_implied_ends(mut self, implied: Option<ImpliedEnds<'d>>) -> Self {
        self.implied_ends = implied;
        self
    }

    /// Hands over the namespaces declared on the root element.
    pub fn bind_item_namespace(&mut self, namespaces: &HashMap<String, String>) {
        self.namespaces.clone_from(namespaces);
    }

    /// The URI bound to `prefix` (`None` for the default namespace) where reading stands.
    ///
    /// Declarations of the open elements, including the start or empty element just
    /// read, win over the root ones given to [`Self::bind_item_namespace`].
    pub fn namespace_of(&self, prefix: Option<&str>) -> Option<&str> {
        let prefix = prefix.unwrap_or("");
        self.scope
            .get(prefix)
            .or_else(|| self.namespaces.get(prefix).map(String::as_str))
    }

    /// Whether `name` is the item element `item` of a format whose namespace is one of
    /// `uris`, with the prefix resolved by the declarations in scope.
    pub fn names_item_in_scope(&self, name: &str, item: &str, uris: &[&str]) -> bool {
        matches_item(name, item, uris, |prefix| self.namespace_of(Some(prefix)))
    }

    fn is_item(&self, scope: ItemScope, name: &str) -> bool {
        match scope.naming {
            ItemName::Qualified => name == scope.item,
            ItemName::Namespace(uris) => self.names_item_in_scope(name, scope.item, uris),
        }
    }

    /// The evidence for a second pass, if a mismatched end tag forced a resynchronisation.
    ///
    /// Recovery from unreadable markup does not count: it needs no second pass.
    pub fn into_resync(mut self) -> Option<Resync> {
        self.resynced.then(|| {
            self.unclosed.sort_unstable();
            Resync {
                unclosed: self.unclosed,
            }
        })
    }

    /// Reads the next event, recording an entity reference that cannot be resolved.
    ///
    /// The events are properly nested: see the type documentation. A bare ampersand
    /// is reported as an `amp` reference, and markup that cannot be read is skipped up
    /// to the next `<`; both set bozo. When the rest of the input cannot be read, the
    /// error is recorded and every further read returns `Eof`.
    pub fn read_event_into<'b>(&mut self, buf: &'b mut Vec<u8>) -> Event<'b> {
        if std::mem::take(&mut self.scope.ends_with_event) {
            let depth = self.depth();
            self.scope.close_below(depth);
        }
        if let Some(event) = self.next_synthesized() {
            return event;
        }
        if self.ended {
            return Event::Eof;
        }
        let before = self.inner.buffer_position();
        match self.inner.read_event_into(buf) {
            Ok(Event::Eof) => {
                self.reach_end();
                Event::Eof
            }
            Ok(event) => {
                let at = usize::try_from(before).map_or(usize::MAX, |b| self.origin + b);
                self.track(event, at)
            }
            Err(error) => self.recover(&error, before),
        }
    }

    fn next_synthesized<'b>(&mut self) -> Option<Event<'b>> {
        if self.pending_ends > 0 {
            self.pending_ends -= 1;
            return Some(Event::End(self.synthesized_end()));
        }
        if let Some(text) = self.pending_text.take() {
            return Some(Event::Text(BytesText::from_escaped(text)));
        }
        let (event, at) = self.replay.take()?;
        self.enter(&event, at);
        Some(event)
    }

    fn track<'b>(&mut self, event: Event<'b>, at: usize) -> Event<'b> {
        if let Event::Start(start) | Event::Empty(start) = &event {
            self.check_start_tag(start);
        }
        let implied = match &event {
            Event::Start(start) | Event::Empty(start) => self.implied_closes(start),
            _ => 0,
        };
        if implied > 0 {
            let depth = self.depth();
            self.scope.close_below(depth);
            self.resync(implied);
            self.replay = Some((event.into_owned(), at));
            return Event::End(self.synthesized_end());
        }
        // A self-closing container holds no items, so the held one keeps them.
        let next_container = matches!(&event, Event::Start(start)
            if self.follows_held_end(start.name().as_ref()));
        if next_container {
            self.replay = Some((event.into_owned(), at));
            return Event::End(self.synthesized_end());
        }
        match &event {
            Event::Start(_) | Event::Empty(_) => self.enter(&event, at),
            Event::End(end) => {
                if let Some(substitute) = self.end_tag(end.name().as_ref()) {
                    return substitute;
                }
            }
            Event::GeneralRef(reference) => {
                self.check_outside_root(false);
                if decode_entity(reference).is_none() {
                    self.unresolved_entities += 1;
                    self.record(Defect::UnresolvedEntity);
                }
            }
            Event::Text(text) => {
                self.check_outside_root(is_xml_blank(text));
                if has_disallowed_char(text) {
                    self.record(Defect::ControlCharacter);
                }
                if has_cdata_end(text) {
                    self.record(Defect::CdataEndInText);
                }
                if text.starts_with('&') {
                    return self.split_bare_ampersand(text);
                }
            }
            Event::CData(data) => {
                self.check_outside_root(false);
                if has_disallowed_char(data) {
                    self.record(Defect::ControlCharacter);
                }
            }
            _ => {}
        }
        event
    }

    /// Whether `name` starts another item container where the held end belongs: the
    /// held one is then applied first, so the new container is not read as its child.
    fn follows_held_end(&self, name: &str) -> bool {
        self.untracked == 0
            && self.held_end == Some(self.ends.len())
            && self
                .implied_ends
                .is_some_and(|i| local_name(name) == i.scope.container)
    }

    /// Applies an end tag; returns the event to report in its place, if not itself.
    fn end_tag<'b>(&mut self, name: &str) -> Option<Event<'b>> {
        let held = self.untracked == 0 && self.held_end == Some(self.ends.len());
        if self.is_stray_container_end(name) {
            // Holding the root's end is never harmless: what follows is outside the root.
            let innermost = self.untracked == 0 && self.name_from_top(0) == name;
            if held || !innermost || self.ends.len() == 1 {
                self.record(Defect::MismatchedEndTag);
            } else {
                self.held_end = Some(self.ends.len());
            }
            return Some(Event::Text(BytesText::new("")));
        }
        match self.close(name) {
            EndAction::Pass => {
                // A second end tag for the element: the held one was surplus.
                if held {
                    self.record(Defect::MismatchedEndTag);
                }
                None
            }
            // Only the held end is missing, and it did occur.
            EndAction::Resync(1) if held => {
                self.pending_ends = 1;
                Some(Event::End(self.synthesized_end()))
            }
            EndAction::Resync(unclosed) => {
                self.record_unclosed(unclosed);
                self.resync(unclosed + 1);
                Some(Event::End(self.synthesized_end()))
            }
            // An empty text event stands in for the dropped tag.
            EndAction::Drop => {
                self.record(Defect::MismatchedEndTag);
                Some(Event::Text(BytesText::new("")))
            }
        }
    }

    /// Opens a start or empty element: its stack level and its namespace declarations.
    fn enter(&mut self, event: &Event<'_>, at: usize) {
        match event {
            Event::Start(start) => {
                self.note_nested_item(start.name().as_ref());
                self.declare_namespaces(start);
                self.open(start.name().as_ref(), at);
            }
            Event::Empty(start) => {
                self.declare_namespaces(start);
                self.scope.ends_with_event = true;
            }
            _ => return,
        }
        self.seen_root = true;
    }

    fn declare_namespaces(&mut self, start: &BytesStart<'_>) {
        if self.ends.len() >= self.max_tracked || !start.attributes_raw().contains("xmlns") {
            return;
        }
        let level = self.ends.len() + 1;
        for attr in start.attributes().with_checks(false).flatten() {
            let key = attr.key.as_ref();
            let prefix = match key.strip_prefix("xmlns") {
                Some("") => "",
                Some(rest) => match rest.strip_prefix(':') {
                    Some(prefix) => prefix,
                    None => continue,
                },
                None => continue,
            };
            self.scope.declare(level, prefix, &attr.value);
        }
    }

    /// Records well-formedness defects of one start or empty tag.
    fn check_start_tag(&mut self, start: &BytesStart<'_>) {
        let raw = start.attributes_raw();
        if self.seen_root && self.depth() == 0 {
            self.record(Defect::ContentAfterRoot);
        }
        if start.name().as_ref().contains('<') || raw.contains('<') {
            self.record(Defect::MarkupInTag);
        }
        if has_disallowed_char(raw) {
            self.record(Defect::ControlCharacter);
        }
        self.check_attribute_references(raw);
        if self.untracked == 0 && self.has_undeclared_prefix(start) {
            self.record(Defect::UndeclaredPrefix);
        }
    }

    fn has_undeclared_prefix(&self, start: &BytesStart<'_>) -> bool {
        let own_attributes = || {
            let mut attributes = start.attributes();
            attributes.with_checks(false);
            attributes.flatten()
        };
        // Collected once: searching the tag for each prefixed name would be quadratic.
        let own: HashSet<&str> = if start.attributes_raw().contains("xmlns:") {
            own_attributes()
                .filter_map(|a| a.key.into_inner().strip_prefix("xmlns:"))
                .collect()
        } else {
            HashSet::new()
        };
        let undeclared = |name: &str| {
            name.split_once(':').is_some_and(|(prefix, _)| {
                !matches!(prefix, "xml" | "xmlns")
                    && self.scope.get(prefix).is_none()
                    && !own.contains(prefix)
            })
        };
        undeclared(start.name().as_ref())
            || (start.attributes_raw().contains(':')
                && own_attributes().any(|a| undeclared(a.key.as_ref())))
    }

    /// Records non-blank content that is not inside the root element.
    const fn check_outside_root(&mut self, blank: bool) {
        if !blank && self.depth() == 0 {
            self.record(if self.seen_root {
                Defect::ContentAfterRoot
            } else {
                Defect::BrokenProlog
            });
        }
    }

    fn note_nested_item(&mut self, name: &str) {
        let Some(ImpliedEnds {
            scope,
            resync: None,
        }) = self.implied_ends
        else {
            return;
        };
        if !self.lookout.nested && self.is_item(scope, name) {
            self.lookout.nested = (0..self.ends.len())
                .any(|from_top| self.is_item(scope, self.name_from_top(from_top)));
        }
    }

    /// Handles the end of input, where elements may still be open.
    ///
    /// Items open below another item are recovered by a second pass, as after a
    /// mismatched end tag.
    fn reach_end(&mut self) {
        if self.depth() == 0 {
            return;
        }
        self.record(Defect::UnclosedRoot);
        if std::mem::take(&mut self.lookout.nested) {
            self.record_unclosed(self.depth());
            self.resynced = true;
        }
    }

    /// Whether `name` would close the item container, or an element around it, although
    /// items still follow.
    fn is_stray_container_end(&mut self, name: &str) -> bool {
        let Some(ImpliedEnds { scope, .. }) = self.implied_ends else {
            return false;
        };
        let levels = self.ends.len();
        let Some(matched) = (0..levels).find(|&from_top| self.name_from_top(from_top) == name)
        else {
            return false;
        };
        // The common end tag: the innermost element, inside the container.
        if matched == 0 && local_name(name) != scope.container {
            return false;
        }
        let Some(container) = self.container_from_top(scope) else {
            return false;
        };
        matched >= container && scope.barrier != Some(local_name(name)) && self.item_follows(scope)
    }

    /// The outermost open element that holds the items, counted from the innermost one.
    fn container_from_top(&self, scope: ItemScope) -> Option<usize> {
        let outermost = |holder| {
            (0..self.ends.len())
                .rev()
                .find(|&from_top| local_name(self.name_from_top(from_top)) == holder)
        };
        outermost(scope.container).or_else(|| scope.fallback_container.and_then(outermost))
    }

    /// Looks ahead for an item start tag that comes before any new container; the answer
    /// is cached, so the scans are linear.
    fn item_follows(&mut self, scope: ItemScope) -> bool {
        let position = usize::try_from(self.inner.buffer_position()).unwrap_or(usize::MAX);
        let here = self.origin.saturating_add(position);
        match self.lookout.next {
            NextItem::Absent => return false,
            NextItem::At(at, boundary) if at >= here => return boundary == Boundary::Item,
            NextItem::At(..) | NextItem::Unknown => {}
        }
        let found = self.input.get(position..).and_then(|rest| {
            find_boundary(rest, |name| {
                if self.is_item(scope, name) {
                    Some(Boundary::Item)
                } else {
                    (local_name(name) == scope.container).then_some(Boundary::Container)
                }
            })
        });
        self.lookout.next = found.map_or(NextItem::Absent, |(at, boundary)| {
            NextItem::At(here + at, boundary)
        });
        matches!(found, Some((_, Boundary::Item)))
    }

    /// Records references in the raw attributes of a tag that cannot be decoded.
    ///
    /// Checked here so that skipped elements are covered too.
    fn check_attribute_references(&mut self, raw: &str) {
        for after in raw.split('&').skip(1) {
            let name = after
                .split_once(';')
                .map(|(name, _)| name)
                .filter(|name| is_reference_name(name));
            match name {
                Some(name) if decode_entity(&BytesRef::new(name)).is_none() => {
                    self.record(Defect::UnresolvedEntity);
                }
                Some(_) => {}
                None => self.record(Defect::BareAmpersandInAttribute),
            }
        }
    }

    /// Records a resynchronisation that emits `ends` synthesized end events in total.
    const fn resync(&mut self, ends: usize) {
        self.record(Defect::MismatchedEndTag);
        self.resynced = true;
        self.pending_ends = ends - 1;
    }

    /// Records the `levels` innermost open elements as left open, in the first pass.
    fn record_unclosed(&mut self, levels: usize) {
        if self.implied_ends.is_some_and(|i| i.resync.is_some()) {
            return;
        }
        let room = self.max_evidence - self.unclosed.len();
        let outermost = self.depth() - levels;
        let tracked = self.starts.iter().skip(outermost);
        let deep = self
            .deep
            .open
            .iter()
            .skip(outermost.saturating_sub(self.starts.len()))
            .map(|(at, _)| at);
        self.unclosed.extend(tracked.chain(deep).take(room));
    }

    /// Number of open elements to close before an item or entry start tag, 0 if none.
    ///
    /// An item below another open item is a sibling of it only if the first pass found
    /// that item and every element above it left open; otherwise it may belong to
    /// foreign or xhtml content and closes nothing. Past the evidence cap that cannot
    /// be told, so it closes nothing either.
    fn implied_closes(&self, start: &BytesStart<'_>) -> usize {
        let Some(ImpliedEnds {
            scope,
            resync: Some(resync),
        }) = self.implied_ends
        else {
            return 0;
        };
        if !self.is_item(scope, start.name().as_ref()) {
            return 0;
        }
        let Some(container) = self.container_from_top(scope) else {
            return 0;
        };
        if container == 0 {
            return 0;
        }
        let name_at = |from_top| self.name_from_top(from_top);
        let left_open = |from_top: usize| {
            let at = self.starts[self.starts.len() - 1 - from_top];
            resync.unclosed.binary_search(&at).is_ok()
        };
        let barred = (0..container).any(|from_top| {
            scope
                .barrier
                .is_some_and(|b| local_name(name_at(from_top)) == b)
                && !left_open(from_top)
        });
        if barred {
            return 0;
        }
        // The innermost element, when it is an item, is the direct parent of nothing else.
        let first = usize::from(self.untracked == 0);
        match (first..container).find(|&from_top| self.is_item(scope, name_at(from_top))) {
            Some(item) if !self.untracked_left_open() || !(0..=item).all(left_open) => 0,
            _ => container + self.untracked,
        }
    }

    /// Whether every untracked element is known to be left open.
    const fn untracked_left_open(&self) -> bool {
        self.untracked == self.deep.len() && self.deep.not_left_open.is_empty()
    }

    /// Turns the text of a bare ampersand into an `amp` reference followed by the rest.
    fn split_bare_ampersand<'b>(&mut self, text: &BytesText<'_>) -> Event<'b> {
        self.record(Defect::BareAmpersand);
        if let Some(rest) = text.strip_prefix('&').filter(|rest| !rest.is_empty()) {
            self.pending_text = Some(rest.to_owned());
        }
        Event::GeneralRef(BytesRef::new("amp"))
    }

    /// Recovers from a read error by skipping to the next `<`, if the error allows it.
    ///
    /// An ill-formed construct is replaced by an empty text event. A syntax error ends
    /// the inner reader, so a new one is started at the next `<`; each kind of syntax
    /// error is recovered once, because its terminator is then missing from the rest of
    /// the input and the same failure again is final. A final error ends the document.
    fn recover<'b>(&mut self, error: &quick_xml::Error, before: u64) -> Event<'b> {
        let recovered = match error {
            quick_xml::Error::IllFormed(_) => self.inner.buffer_position() > before,
            quick_xml::Error::Syntax(kind) => self.restart_after(*kind),
            _ => false,
        };
        self.record_xml_error(error);
        if recovered {
            Event::Text(BytesText::new(""))
        } else {
            self.ended = true;
            self.reach_end();
            Event::Eof
        }
    }

    fn restart_after(&mut self, kind: SyntaxError) -> bool {
        let seen = discriminant(&kind);
        if self.recovered.contains(&seen) {
            return false;
        }
        let from = usize::try_from(self.inner.error_position()).map_or(usize::MAX, |at| at + 1);
        let Some(offset) = self
            .input
            .get(from..)
            .and_then(|rest| rest.iter().position(|&b| b == b'<'))
        else {
            return false;
        };
        self.recovered.push(seen);
        self.input = &self.input[from + offset..];
        self.origin += from + offset;
        let config = self.inner.config().clone();
        self.inner = Reader::from_reader(self.input);
        *self.inner.config_mut() = config;
        true
    }

    fn open(&mut self, name: &str, at: usize) {
        if self.ends.len() < self.max_tracked {
            self.names.push_str(name);
            self.ends.push(self.names.len());
            self.starts.push(at);
        } else {
            if self.untracked < self.max_evidence {
                let left_open = self
                    .implied_ends
                    .and_then(|i| i.resync)
                    .is_some_and(|r| r.unclosed.binary_search(&at).is_ok());
                self.deep.push(name, at, left_open);
            }
            self.untracked += 1;
        }
    }

    fn close_untracked(&mut self) {
        self.untracked -= 1;
        self.deep.truncate(self.untracked);
    }

    /// Decides what to do with an end tag named `name` and updates the stack.
    ///
    /// Untracked elements beyond `deep` have no recorded name, so while there are any, an
    /// end tag that names a tracked element other than the innermost one is taken to close
    /// everything inside it, and any other end tag closes one untracked element.
    fn close(&mut self, name: &str) -> EndAction {
        let all_named = self.untracked == self.deep.len();
        if all_named && let Some(above) = self.deep.above(name) {
            if above > 0 {
                return EndAction::Resync(above);
            }
            self.close_untracked();
            return EndAction::Pass;
        }
        match (0..self.ends.len()).find(|&from_top| self.name_from_top(from_top) == name) {
            Some(0) if self.untracked == 0 => {
                self.pop_name();
                EndAction::Pass
            }
            Some(0) | None if !all_named => {
                self.close_untracked();
                EndAction::Pass
            }
            Some(unclosed) => EndAction::Resync(self.untracked + unclosed),
            None => EndAction::Drop,
        }
    }

    /// The name of the open element `from_top` levels below the innermost one.
    fn name_from_top(&self, from_top: usize) -> &str {
        let index = self.ends.len() - 1 - from_top;
        let start = index.checked_sub(1).map_or(0, |prev| self.ends[prev]);
        self.names.get(start..self.ends[index]).unwrap_or_default()
    }

    /// Drops the innermost open element without allocating.
    fn pop_name(&mut self) {
        let start = self
            .ends
            .len()
            .checked_sub(2)
            .map_or(0, |prev| self.ends[prev]);
        self.ends.pop();
        self.starts.pop();
        self.names.truncate(start);
        self.scope.close_below(self.ends.len());
        self.held_end = self.held_end.filter(|&level| level <= self.ends.len());
    }

    /// An end event for the innermost open element.
    ///
    /// Parsers match ends by name, so an untracked element keeps its recorded one; past
    /// the evidence cap it has none and its end event carries an empty name.
    fn synthesized_end(&mut self) -> BytesEnd<'static> {
        if self.untracked > 0 {
            let name = self
                .deep
                .open
                .last()
                .filter(|_| self.untracked == self.deep.len())
                .map_or_else(String::new, |(_, name)| name.to_string());
            self.close_untracked();
            return BytesEnd::new(name);
        }
        let name = self.name_from_top(0).to_owned();
        self.pop_name();
        BytesEnd::new(name)
    }

    fn record_xml_error(&mut self, error: &quick_xml::Error) {
        self.xml_error.get_or_insert_with(|| {
            let cause = std::fmt::from_fn(|f| fmt_xml_error(error, f));
            format!("XML parsing error: {cause}")
        });
    }

    /// Number of elements currently open.
    pub const fn depth(&self) -> usize {
        self.ends.len() + self.untracked
    }

    /// Whether reading stopped at markup that cannot be recovered from.
    pub const fn ended_by_error(&self) -> bool {
        self.ended
    }

    /// Number of entity references read so far that could not be resolved.
    pub const fn unresolved_entities(&self) -> usize {
        self.unresolved_entities
    }

    /// Records content beyond the nesting limit that was dropped.
    pub const fn record_excess_depth(&mut self) {
        self.record(Defect::ExcessDepth);
    }

    /// Records a text field cut to `max_text_length`.
    pub const fn record_text_truncated(&mut self, max_len: usize) {
        self.truncated_at = max_len;
        self.record(Defect::TextTruncated);
    }

    /// Records an xhtml text construct that lacks its `<div>` wrapper.
    pub const fn record_missing_xhtml_div(&mut self) {
        self.record(Defect::MissingXhtmlDiv);
    }

    /// Whether an xhtml text construct without a wrapper was recorded.
    #[cfg(test)]
    pub const fn missing_xhtml_div(&self) -> bool {
        self.has(Defect::MissingXhtmlDiv)
    }

    #[cfg(test)]
    const fn has_mismatched_end_tag(&self) -> bool {
        self.has(Defect::MismatchedEndTag)
    }

    const fn record(&mut self, defect: Defect) {
        self.defects |= defect.bit();
    }

    const fn has(&self, defect: Defect) -> bool {
        self.defects & defect.bit() != 0
    }

    /// Marks `feed` as bozo if any defect was recorded.
    ///
    /// An earlier, more specific `bozo_exception` is kept.
    pub fn report_defects(&self, feed: &mut ParsedFeed) {
        let reason = if let Some(error) = &self.xml_error {
            error.clone()
        } else if let Some(defect) = Defect::BY_PRIORITY.into_iter().find(|&d| self.has(d)) {
            match defect {
                Defect::TextTruncated => {
                    format!("{} of {} bytes", defect.reason(), self.truncated_at)
                }
                other => other.reason().to_string(),
            }
        } else {
            return;
        };
        feed.bozo = true;
        feed.bozo_exception.get_or_insert(reason);
    }
}

/// What the reader does with an end tag.
enum EndAction {
    /// The tag closes the innermost open element.
    Pass,
    /// The tag closes an element this many levels down, untracked ones included; the
    /// levels above are unclosed.
    Resync(usize),
    /// The tag matches no open element.
    Drop,
}

/// XML event-loop plumbing shared by every parser helper.
///
/// Carries the reader, its reusable event buffer, and the active
/// [`ParserLimits`]. Every helper that consumes XML events borrows the
/// `reader`/`buf` pair from here instead of taking them as separate
/// parameters.
pub struct XmlCtx<'r, 'd> {
    /// The XML event reader positioned at the current parse location.
    pub reader: &'r mut XmlReader<'d>,
    /// Reusable buffer for `reader.read_event_into`; cleared between events.
    pub buf: &'r mut Vec<u8>,
    /// Parser resource limits (nesting depth, text length, entry count, ...).
    pub limits: &'r ParserLimits,
}

impl<'d> XmlCtx<'_, 'd> {
    /// Reborrow this context for a nested call.
    ///
    /// Required because [`EntryCtx`] holds `XmlCtx` by value while the
    /// caller must retain use of its own `reader`/`buf` afterwards.
    pub const fn reborrow(&mut self) -> XmlCtx<'_, 'd> {
        XmlCtx {
            reader: &mut *self.reader,
            buf: &mut *self.buf,
            limits: self.limits,
        }
    }
}

/// Per-item (RSS/RSS 1.0) or per-entry (Atom) parsing context.
///
/// Built at the top of `parse_item`/`parse_entry`. Carries the read-only context
/// (xml:base, xml:lang) plus accumulators written while walking an item/entry's
/// children.
pub struct EntryCtx<'r, 'd, 'p> {
    /// XML event-loop plumbing (reader, buffer, limits).
    pub xml: XmlCtx<'r, 'd>,
    /// The xml:base resolution context inherited from the enclosing feed/channel.
    pub base: &'p BaseUrlContext,
    /// The effective xml:lang for this item/entry, if any.
    pub lang: Option<&'p str>,
    /// The first bozo cause the reader cannot see itself (`GeoRSS` GML
    /// `srsDimension` mismatch, malformed attributes), reported once the
    /// item/entry has been fully parsed.
    pub bozo_reason: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disallowed_chars_are_found_at_every_chunk_position() {
        for at in 0..=96 {
            let around = |c| format!("{}{c}{}", "a".repeat(at), "b".repeat(at % 40));
            for bad in ['\0', '\u{1}', '\u{B}', '\u{1F}', '\u{FFFE}', '\u{FFFF}'] {
                assert!(has_disallowed_char(&around(bad)), "{bad:?} at {at}");
            }
            // U+FEFF, U+FFFD and U+FF21 share the lead byte of the noncharacters.
            for good in ['\t', '\n', '\r', ' ', '\u{FEFF}', '\u{FFFD}', '\u{FF21}'] {
                assert!(!has_disallowed_char(&around(good)), "{good:?} at {at}");
            }
        }
    }

    #[test]
    fn cdata_end_is_found_only_when_complete() {
        for at in 0..=64 {
            let pad = "a".repeat(at);
            assert!(has_cdata_end(&format!("{pad}]]>")), "at {at}");
            assert!(has_cdata_end(&format!(">{pad}]]]>b")), "at {at}");
        }
        for text in ["", ">", "]>", "]] >", "]]", "a>]]", "]>]>", "]>]"] {
            assert!(!has_cdata_end(text), "{text:?}");
        }
    }

    /// Reads every event of `xml` and renders start tags as `<n>`, end tags as `</n>`.
    fn trace<'d>(xml: &'d [u8], limits: &ParserLimits) -> (String, XmlReader<'d>) {
        let mut reader = XmlReader::with_limits(xml, limits);
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Start(e) => tags.push(format!("<{}>", e.name().as_ref())),
                Event::End(e) => tags.push(format!("</{}>", e.name().as_ref())),
                Event::Eof => break,
                _ => {}
            }
        }
        (tags.concat(), reader)
    }

    #[test]
    fn unclosed_inner_elements_get_synthesized_ends() {
        let (out, reader) = trace(b"<a><b><c>x</b></a>", &ParserLimits::default());
        assert_eq!(out, "<a><b><c></c></b></a>");
        assert!(reader.has_mismatched_end_tag());
        assert_eq!(reader.depth(), 0);
    }

    #[test]
    fn unmatched_end_tags_are_dropped() {
        let (out, reader) = trace(b"<a></x></y></a></z>", &ParserLimits::default());
        assert_eq!(out, "<a></a>");
        assert!(reader.has_mismatched_end_tag());
    }

    #[test]
    fn well_formed_input_reports_no_defect() {
        let (out, reader) = trace(b"<a><b/><c></c></a>", &ParserLimits::default());
        assert_eq!(out, "<a><c></c></a>");
        assert!(!reader.has_mismatched_end_tag());
    }

    #[test]
    fn levels_beyond_the_cap_are_counted_not_tracked() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let (out, reader) = trace(b"<a><b><c><d></d></c></b></a>", &limits);
        assert_eq!(out, "<a><b><c><d></d></c></b></a>");
        assert!(!reader.has_mismatched_end_tag());
        assert_eq!(reader.depth(), 0);
    }

    #[test]
    fn end_tag_of_an_outer_element_closes_untracked_levels_too() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let (out, reader) = trace(b"<a><b><c><c></a>", &limits);
        assert_eq!(out, "<a><b><c><c></c></c></b></a>");
        assert!(reader.has_mismatched_end_tag());
        assert_eq!(reader.depth(), 0);
    }

    #[test]
    fn end_tags_beyond_the_cap_match_their_own_element() {
        let limits = ParserLimits::default().with_max_nesting_depth(1);
        let (out, reader) = trace(b"<a><a><b></b></a></a>", &limits);
        assert_eq!(out, "<a><a><b></b></a></a>");
        assert!(!reader.has_mismatched_end_tag());

        let (stray, reader) = trace(b"<a><b></x></b></a>", &limits);
        assert_eq!(stray, "<a><b></b></a>");
        assert!(reader.has_mismatched_end_tag());
    }

    #[test]
    fn the_cap_is_exclusive_of_one_more_level() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        // Both levels are tracked at the cap, so the names are recovered.
        let (at_cap, _) = trace(b"<a><b></a>", &limits);
        assert_eq!(at_cap, "<a><b></b></a>");
        // The third level is untracked: its end is synthesized from the recorded name.
        let (beyond, _) = trace(b"<a><b><c></a>", &limits);
        assert_eq!(beyond, "<a><b><c></c></b></a>");
    }

    const ITEM_SCOPE: ItemScope = ItemScope {
        item: "item",
        naming: ItemName::Qualified,
        container: "channel",
        fallback_container: None,
        barrier: None,
    };

    /// A second pass for which the first one found nothing left open.
    const NOTHING_LEFT_OPEN: &Resync = &Resync {
        unclosed: Vec::new(),
    };

    const fn implied(scope: ItemScope) -> ImpliedEnds<'static> {
        ImpliedEnds {
            scope,
            resync: Some(NOTHING_LEFT_OPEN),
        }
    }

    fn trace_implied(xml: &[u8], limits: &ParserLimits) -> (String, bool) {
        let mut reader =
            XmlReader::with_limits(xml, limits).with_implied_ends(Some(implied(ITEM_SCOPE)));
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Start(e) => tags.push(format!("<{}>", e.name().as_ref())),
                Event::Empty(e) => tags.push(format!("<{}/>", e.name().as_ref())),
                Event::End(e) => tags.push(format!("</{}>", e.name().as_ref())),
                Event::Eof => break,
                _ => {}
            }
        }
        (tags.concat(), reader.into_resync().is_some())
    }

    #[test]
    fn item_closes_unclosed_children_of_the_container() {
        let (out, resynced) = trace_implied(
            b"<channel><foo><bar><item/></channel>",
            &ParserLimits::default(),
        );
        assert_eq!(out, "<channel><foo><bar></bar></foo><item/></channel>");
        assert!(resynced);
    }

    #[test]
    fn item_directly_inside_the_container_is_not_replayed() {
        let (out, resynced) = trace_implied(
            b"<channel><item></item></channel>",
            &ParserLimits::default(),
        );
        assert_eq!(out, "<channel><item></item></channel>");
        assert!(!resynced);
    }

    #[test]
    fn implied_ends_count_untracked_levels() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let (out, resynced) = trace_implied(b"<channel><a><b><item></item></channel>", &limits);
        assert_eq!(out, "<channel><a><b></b></a><item></item></channel>");
        assert!(resynced);
    }

    #[test]
    fn item_in_closed_content_past_the_cap_closes_nothing() {
        let xml = b"<channel><item><a><b><item></item></b><item></item></channel>";
        let limits = ParserLimits::default().with_max_nesting_depth(3);
        let read = |resync| {
            let mut reader =
                XmlReader::with_limits(xml, &limits).with_implied_ends(Some(ImpliedEnds {
                    scope: ITEM_SCOPE,
                    resync,
                }));
            let mut buf = Vec::new();
            let mut tags = Vec::new();
            loop {
                buf.clear();
                match reader.read_event_into(&mut buf) {
                    Event::Start(e) => tags.push(format!("<{}>", e.name().as_ref())),
                    Event::End(e) => tags.push(format!("</{}>", e.name().as_ref())),
                    Event::Eof => break,
                    _ => {}
                }
            }
            (tags.concat(), reader.into_resync())
        };

        let resync = read(None).1.expect("the container end resynchronises");
        assert_eq!(
            read(Some(&resync)).0,
            "<channel><item><a><b><item></item></b></a></item><item></item></channel>"
        );
    }

    #[test]
    fn prefixed_item_name_is_not_an_item_for_qualified_naming() {
        let (out, resynced) = trace_implied(
            b"<channel><foo><x:item/></channel>",
            &ParserLimits::default(),
        );
        assert_eq!(out, "<channel><foo><x:item/></foo></channel>");
        assert!(resynced);
    }

    #[test]
    fn only_elements_left_open_are_recorded_at_their_offsets() {
        let (_, reader) = trace(b"<a><b><c><d></d></b></a>", &ParserLimits::default());
        let resync = reader.into_resync();
        assert_eq!(resync.map(|r| r.unclosed), Some(vec![6]));
    }

    #[test]
    fn offsets_stay_absolute_after_a_restart() {
        let (_, reader) = trace(b"<a><!-- x <b><c></b></a>", &ParserLimits::default());
        let resync = reader.into_resync();
        assert_eq!(resync.map(|r| r.unclosed), Some(vec![13]));
    }

    #[test]
    fn recorded_evidence_is_capped() {
        let xml = format!("<a>{}</a>", "<b>".repeat(MIN_EVIDENCE + 100));
        let limits = ParserLimits::default()
            .with_max_entries(1)
            .with_max_nesting_depth(MIN_EVIDENCE * 2);
        let (_, reader) = trace(xml.as_bytes(), &limits);
        let resync = reader.into_resync();
        assert_eq!(resync.map(|r| r.unclosed.len()), Some(MIN_EVIDENCE));
    }

    #[test]
    fn evidence_cap_follows_max_entries_within_bounds() {
        let cap = |entries| evidence_cap(&ParserLimits::default().with_max_entries(entries));
        assert_eq!(cap(0), MIN_EVIDENCE);
        assert_eq!(cap(10_000), 10_000 * EVIDENCE_PER_ENTRY);
        assert_eq!(cap(usize::MAX), MAX_EVIDENCE);
    }

    #[test]
    fn deep_elements_closed_later_block_the_implied_close_until_they_close() {
        let mut deep = DeepStack::default();
        deep.push("a", 0, true);
        deep.push("b", 3, false);
        deep.push("c", 6, true);
        assert_eq!(deep.not_left_open, [1]);
        deep.truncate(2);
        assert_eq!(deep.not_left_open, [1]);
        deep.truncate(1);
        assert!(deep.not_left_open.is_empty());
    }

    #[test]
    fn only_unreadable_markup_ends_reading_by_error() {
        let limits = ParserLimits::default();
        let (_, truncated) = trace(b"<a><b>", &limits);
        assert!(!truncated.ended_by_error());
        let (_, unreadable) = trace(b"<a><!-- x", &limits);
        assert!(unreadable.ended_by_error());
    }

    #[test]
    fn item_below_a_left_open_item_closes_it() {
        let xml = b"<channel><item><foo><item/></channel>";
        let limits = ParserLimits::default();
        let feed = parse_with_implied_ends(ITEM_SCOPE, |implied| {
            let mut reader = XmlReader::with_limits(xml, &limits).with_implied_ends(implied);
            let mut buf = Vec::new();
            let mut feed = ParsedFeed::new();
            loop {
                buf.clear();
                match reader.read_event_into(&mut buf) {
                    Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "item" => {
                        if reader.depth() <= 2 {
                            feed.entries.push(crate::types::Entry::default());
                        }
                    }
                    Event::Eof => break,
                    _ => {}
                }
            }
            (feed, reader.into_resync())
        });
        assert_eq!(feed.entries.len(), 2);
    }

    #[test]
    fn item_nested_in_foreign_content_below_an_item_closes_nothing() {
        let (out, _) = trace_implied(
            b"<channel><item><p><item/></p></item></channel>",
            &ParserLimits::default(),
        );
        assert_eq!(out, "<channel><item><p><item/></p></item></channel>");
    }

    #[test]
    fn namespace_naming_accepts_an_unbound_prefix() {
        let scope = ItemScope {
            naming: ItemName::Namespace(&["urn:items"]),
            ..ITEM_SCOPE
        };
        let mut reader = XmlReader::new(b"<channel><foo><r:item/></channel>")
            .with_implied_ends(Some(implied(scope)));
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::End(e) => tags.push(format!("</{}>", e.name().as_ref())),
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(tags, ["</foo>", "</channel>"]);
    }

    fn feed_titled(title: &str, entries: usize) -> ParsedFeed {
        let mut feed = ParsedFeed::new();
        feed.feed.title = Some(title.into());
        feed.entries.resize_with(entries, Default::default);
        feed
    }

    #[test]
    fn a_prefix_bound_to_another_namespace_is_not_an_item() {
        let mut reader = XmlReader::new(b"");
        reader.bind_item_namespace(&HashMap::from([
            ("p".to_string(), "urn:items".to_string()),
            ("x".to_string(), "urn:x".to_string()),
        ]));
        let is_item = |name| reader.names_item_in_scope(name, "item", &["urn:items"]);
        assert!(is_item("item"));
        assert!(is_item("p:item"));
        assert!(!is_item("x:item"));
    }

    #[test]
    fn second_pass_wins_only_with_strictly_more_entries() {
        let passes = |second: usize| {
            parse_with_implied_ends(ITEM_SCOPE, |implied| {
                if implied.is_some_and(|i| i.resync.is_some()) {
                    (feed_titled("second", second), None)
                } else {
                    (feed_titled("first", 2), Some(Resync { unclosed: vec![] }))
                }
            })
        };
        assert_eq!(passes(2).feed.title.as_deref(), Some("first"));
        assert_eq!(passes(3).feed.title.as_deref(), Some("second"));
    }

    #[test]
    fn second_pass_is_skipped_without_a_resync() {
        let feed = parse_with_implied_ends(ITEM_SCOPE, |implied| {
            assert!(implied.is_some_and(|i| i.resync.is_none()));
            (feed_titled("first", 0), None)
        });
        assert_eq!(feed.feed.title.as_deref(), Some("first"));
    }

    #[test]
    fn a_late_base_repeats_only_the_kept_pass() {
        let passes = |second: usize| {
            let mut seen = Vec::new();
            parse_with_late_base(ITEM_SCOPE, |implied, base| {
                let resynced = implied.is_some_and(|i| i.resync.is_some());
                seen.push((resynced, base.map(str::to_owned)));
                let entries = if resynced { second } else { 2 };
                let resync = (!resynced).then(|| Resync { unclosed: vec![] });
                (feed_titled("t", entries), resync, Some("b".to_string()))
            });
            seen
        };
        let repeated = |resynced| {
            [
                (false, None),
                (true, None),
                (resynced, Some("b".to_string())),
            ]
        };
        assert_eq!(passes(2), repeated(false));
        assert_eq!(passes(3), repeated(true));
    }

    #[test]
    fn bare_ampersand_is_split_into_a_reference_and_the_rest() {
        let mut reader = XmlReader::new(b"<a>AT&T</a>");
        let mut buf = Vec::new();
        let mut seen = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Text(t) => seen.push(format!("text:{}", &*t)),
                Event::GeneralRef(r) => seen.push(format!("ref:{}", r.as_ref())),
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(seen, ["text:AT", "ref:amp", "text:T"]);
        assert!(reader.has(Defect::BareAmpersand));
    }

    #[test]
    fn syntax_error_resumes_at_the_next_markup_once_per_kind() {
        let mut reader = XmlReader::new(b"<a><!-- x <b>t</b></a>");
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Start(e) => tags.push(e.name().as_ref().to_owned()),
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(tags, ["a", "b"]);
        assert!(reader.into_resync().is_none());
    }

    #[test]
    fn container_is_the_outermost_open_element_of_that_name() {
        let (out, _) = trace_implied(
            b"<channel><foo><channel><item/></channel></foo></channel>",
            &ParserLimits::default(),
        );
        assert_eq!(
            out,
            "<channel><foo><channel></channel></foo><item/></channel>"
        );
    }

    #[test]
    fn barrier_element_is_not_closed_implicitly() {
        let scope = ItemScope {
            barrier: Some("channel"),
            container: "RDF",
            ..ITEM_SCOPE
        };
        let mut reader = XmlReader::new(b"<RDF><channel><item/></channel></RDF>")
            .with_implied_ends(Some(implied(scope)));
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if matches!(reader.read_event_into(&mut buf), Event::Eof) {
                break;
            }
        }
        assert!(reader.into_resync().is_none());
    }

    #[test]
    fn structural_defect_outranks_a_bare_ampersand() {
        let mut reader = XmlReader::new(b"<a><b>AT&T</a>");
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if matches!(reader.read_event_into(&mut buf), Event::Eof) {
                break;
            }
        }
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        assert_eq!(
            feed.bozo_exception.as_deref(),
            Some("Mismatched or unmatched end tag")
        );
    }

    #[test]
    fn depth_counts_tracked_and_untracked_levels() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let xml = b"<a><b><c><d></d></c></b></a>";
        let mut reader = XmlReader::with_limits(xml, &limits);
        let mut buf = Vec::new();
        let mut depths = Vec::new();
        loop {
            buf.clear();
            let event = reader.read_event_into(&mut buf);
            if matches!(event, Event::Eof) {
                break;
            }
            depths.push(reader.depth());
        }
        assert_eq!(depths, [1, 2, 3, 4, 3, 2, 1, 0]);
    }

    /// Reads `xml` to the end and returns the bozo reason.
    fn defect_of(xml: &str) -> Option<String> {
        let (_, reader) = trace(xml.as_bytes(), &ParserLimits::default());
        let mut feed = ParsedFeed::new();
        reader.report_defects(&mut feed);
        feed.bozo_exception
    }

    #[test]
    fn ill_formed_documents_are_reported() {
        for (xml, defect) in [
            ("<a><b></b>", Defect::UnclosedRoot),
            ("<a/><x/>", Defect::ContentAfterRoot),
            ("<a></a>junk", Defect::ContentAfterRoot),
            ("junk<a></a>", Defect::BrokenProlog),
            ("<a><b c=\"<\"/></a>", Defect::MarkupInTag),
            ("<a><b c<d=\"1\">t</b></a>", Defect::MarkupInTag),
            ("<a><z:b/></a>", Defect::UndeclaredPrefix),
            ("<a z:c=\"1\"/>", Defect::UndeclaredPrefix),
            (
                "<a><w xmlns:z=\"u\"/><z:b></z:b></a>",
                Defect::UndeclaredPrefix,
            ),
            ("<a>\u{1}</a>", Defect::ControlCharacter),
            ("<a>]]></a>", Defect::CdataEndInText),
        ] {
            assert_eq!(defect_of(xml).as_deref(), Some(defect.reason()), "{xml:?}");
        }
    }

    #[test]
    fn well_formed_edge_cases_are_not_reported() {
        for xml in [
            "<?xml version=\"1.0\"?>\n<a xml:lang=\"en\">\t> ]] </a>\n<!-- c --><?pi?>\n",
            "<a xmlns:z=\"u\"><w><z:b z:c=\"1\"/></w></a>",
            "<z:a xmlns:z=\"u\"/>",
            "<a><![CDATA[]]]]></a>",
        ] {
            assert_eq!(defect_of(xml), None, "{xml:?}");
        }
    }

    #[test]
    fn declarations_are_scoped_to_their_element() {
        let mut reader = XmlReader::new(b"<a xmlns=\"root\"><b xmlns:z=\"u\"/><c/></a>");
        let mut buf = Vec::new();
        let mut seen = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Start(_) | Event::Empty(_) => seen.push((
                    reader.namespace_of(None).map(str::to_owned),
                    reader.namespace_of(Some("z")).map(str::to_owned),
                )),
                Event::Eof => break,
                _ => {}
            }
        }
        let root = Some("root".to_owned());
        assert_eq!(
            seen,
            [
                (root.clone(), None),
                (root.clone(), Some("u".to_owned())),
                (root, None)
            ]
        );
    }

    #[test]
    fn locally_bound_foreign_prefix_is_not_an_item() {
        let mut reader = XmlReader::new(b"<x:item xmlns:x=\"urn:x\">");
        let mut buf = Vec::new();
        reader.read_event_into(&mut buf);
        assert!(!reader.names_item_in_scope("x:item", "item", &["urn:items"]));
        assert!(reader.names_item_in_scope("y:item", "item", &["urn:items"]));
    }

    fn trace_first_pass(xml: &[u8]) -> (String, bool) {
        let mut reader = XmlReader::new(xml).with_implied_ends(Some(ImpliedEnds {
            scope: ITEM_SCOPE,
            resync: None,
        }));
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf) {
                Event::Start(e) => tags.push(format!("<{}>", e.name().as_ref())),
                Event::End(e) => tags.push(format!("</{}>", e.name().as_ref())),
                Event::Eof => break,
                _ => {}
            }
        }
        (tags.concat(), reader.into_resync().is_some())
    }

    #[test]
    fn container_end_followed_by_an_item_is_dropped() {
        let (out, _) = trace_first_pass(b"<rss><channel></channel></rss><item></item>");
        assert_eq!(out, "<rss><channel><item></item>");
    }

    #[test]
    fn a_held_container_end_is_a_defect_only_when_surplus() {
        let bozo_after = |xml: &[u8]| {
            let mut reader = XmlReader::new(xml).with_implied_ends(Some(ImpliedEnds {
                scope: ITEM_SCOPE,
                resync: None,
            }));
            let mut buf = Vec::new();
            while !matches!(reader.read_event_into(&mut buf), Event::Eof) {
                buf.clear();
            }
            let mut feed = ParsedFeed::new();
            reader.report_defects(&mut feed);
            (feed.bozo, reader.into_resync().is_some())
        };
        assert_eq!(
            bozo_after(b"<rss><channel></channel><item/><item></item></rss>"),
            (false, false)
        );
        for xml in [
            &b"<rss><channel></channel><item/></channel></rss>"[..],
            b"<rss><channel></channel></channel><item/></rss>",
            b"<rss><channel></rss><item/></channel></rss>",
            b"<rss><channel></channel><item/>",
        ] {
            assert!(bozo_after(xml).0, "{}", String::from_utf8_lossy(xml));
        }
    }

    #[test]
    fn container_end_followed_by_a_commented_item_closes() {
        let (out, _) = trace_first_pass(b"<channel></channel><!-- <item> --><![CDATA[<item>]]>");
        assert_eq!(out, "<channel></channel>");
    }

    #[test]
    fn truncation_with_nested_items_asks_for_a_second_pass() {
        assert!(trace_first_pass(b"<channel><item><foo><item></item>").1);
        assert!(!trace_first_pass(b"<channel><item></item><item><foo>").1);
    }
}
