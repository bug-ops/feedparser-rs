//! Exact pre-flight of the work the HTML serializer will do on a fragment.
//!
//! html5ever's serializer rescans up to the next `<`, `>` or end of the text node for
//! every `&` and `0xC2` byte, so serializing is quadratic in long text runs (#684). Which
//! bytes end up in one text node depends on the tree builder, so the fragment is parsed
//! with a sink that keeps only the tree shape and a running cost per text node. The parse
//! also holds the markup of the elements, and the formatting elements left open together with
//! their attributes, to a budget.
//!
//! The sink mirrors the DOM ammonia builds (`ammonia::rcdom`), in the same `div` context:
//! adjacent appended text merges, moved nodes never do.

use super::sanitize::{ACTIVE_ELEMENTS, FORMATTING_ELEMENTS, LINK_REL, contains_name_ci};
use html5ever::interface::tree_builder::{ElementFlags, NodeOrText, QuirksMode, Tracer, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{
    Attribute, ExpandedName, ParseOpts, Parser, QualName, local_name, ns, parse_fragment,
};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

/// Serializer steps allowed per input byte.
const COST_PER_INPUT_BYTE: u64 = 256;

/// Bytes of element markup allowed per input byte.
const MARKUP_PER_INPUT_BYTE: u64 = 16;

/// Element markup every fragment may stand for, however short it is.
const MARKUP_FLOOR: u64 = 4096;

/// Most characters to rescan that a fragment with tags may hold and still go unparsed.
const MAX_UNPARSED_SPECIALS: u64 = 64;

/// Bytes handed to the parser between two looks at the cost, so that an over-budget
/// fragment is abandoned soon after it passes a limit.
const CHUNK_LEN: usize = 128;

/// Weight of the formatting elements a fragment may hold open at once, see
/// [`formatting_weight`]: the tree builder looks through them, attributes included, for later
/// tags.
const MAX_OPEN_FORMATTING: usize = 256;

/// Elements whose tags open and close nothing but themselves.
const PHRASING_ELEMENTS: &[&str] = &[
    "abbr", "cite", "del", "ins", "kbd", "mark", "q", "span", "sub", "sup",
];

/// Void elements that may stand inside a formatting element.
const VOID_PHRASING_ELEMENTS: &[&str] = &["br", "img", "wbr"];

/// Attribute values below this length are scanned again rather than memoized.
const MEMO_MIN_LEN: usize = 64;

/// Scan results of long attribute values, by buffer.
type ValueMemo = HashMap<(*const u8, usize), u64>;

/// What serializing a parsed fragment takes, and the limit it is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cost {
    /// Bytes the serializer rescans in text and attribute values.
    rescans: u64,
    /// Bytes of markup the elements of the tree stand for.
    markup: u64,
}

impl Cost {
    fn budget_for(input: &str) -> Self {
        let len = input.len() as u64;
        Self {
            rescans: COST_PER_INPUT_BYTE.saturating_mul(len),
            markup: MARKUP_PER_INPUT_BYTE.saturating_mul(len).max(MARKUP_FLOOR),
        }
    }

    const fn exceeds(self, budget: Self) -> bool {
        self.rescans > budget.rescans || self.markup > budget.markup
    }
}

/// What is left of the allowance for the URLs written into one value in place of its relative
/// references, which the pre-flight does not see. `None` once a URL did not fit: resolving
/// further ones would cost time for nothing.
pub(super) struct UrlBudget(Mutex<Option<Cost>>);

impl UrlBudget {
    /// The budget of `input`, without the floor that short fragments get for their markup:
    /// every URL under it grows with the base, not with the input.
    pub(super) const fn new(input: &str) -> Self {
        let len = input.len() as u64;
        Self(Mutex::new(Some(Cost {
            rescans: COST_PER_INPUT_BYTE.saturating_mul(len),
            markup: MARKUP_PER_INPUT_BYTE.saturating_mul(len),
        })))
    }

    /// Whether a URL has been refused, so that no further one will be admitted.
    pub(super) fn is_spent(&self) -> bool {
        self.left().is_none()
    }

    /// Charges `url` to the budget, unless it does not fit.
    pub(super) fn admits(&self, url: &str) -> bool {
        let mut left = self.left();
        *left = left.and_then(|left| {
            Some(Cost {
                rescans: left.rescans.checked_sub(rescan_cost(url))?,
                markup: left.markup.checked_sub(serialized_len(url))?,
            })
        });
        left.is_some()
    }

    fn left(&self) -> MutexGuard<'_, Option<Cost>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether sanitizing `input`, the value `original` or a rewrite of it, stays linear in the
/// length of `original`.
pub(super) fn within_serializer_budget(input: &str, original: &str) -> bool {
    needs_no_preflight(input, original)
        || serialization_cost(input, Cost::budget_for(original)).is_some()
}

/// Whether the bytes of `input` alone show that the pre-flight would accept it.
fn needs_no_preflight(input: &str, original: &str) -> bool {
    let (mut ampersands, mut lead_bytes) = (0u64, 0u64);
    let (mut has_tag_open, mut has_formatting) = (false, false);
    for (at, byte) in input.bytes().enumerate() {
        match byte {
            b'&' => ampersands += 1,
            0xC2 => lead_bytes += 1,
            b'<' => {
                has_tag_open = true;
                has_formatting =
                    has_formatting || opens_formatting_element(&input.as_bytes()[at + 1..]);
            }
            _ => {}
        }
    }
    // A reference yields at most two code points, hence two specials per `&`.
    let specials = ampersands.saturating_mul(2).saturating_add(lead_bytes);
    if !has_tag_open && specials <= COST_PER_INPUT_BYTE {
        return true;
    }
    // Without clones, rescans <= 3 * specials * len (NUL triples), under 256 * len at 64 specials.
    (specials == 0 || (specials <= MAX_UNPARSED_SPECIALS && input == original))
        && (!has_formatting || keeps_formatting_closed(input.as_bytes()))
}

/// Whether the bytes after a `<` are the start of a formatting element's start tag.
fn opens_formatting_element(after_angle: &[u8]) -> bool {
    FORMATTING_ELEMENTS.iter().any(|name| {
        after_angle
            .split_at_checked(name.len())
            .is_some_and(|(head, tail)| {
                head.eq_ignore_ascii_case(name.as_bytes())
                    && tail
                        .first()
                        .is_none_or(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
            })
    })
}

/// Name bytes that weigh as much as one more attribute.
const NAME_BYTES_PER_WEIGHT: usize = 64;

/// What one formatting element weighs: itself and each of its attributes, more for a long name.
/// To compare elements the tree builder copies the attributes and sorts them by name, byte by
/// byte; values are only compared against those of the tag just read, so they weigh nothing.
fn formatting_weight(name_lengths: impl Iterator<Item = usize>) -> NonZeroUsize {
    name_lengths.fold(NonZeroUsize::MIN, |weight, len| {
        weight.saturating_add(attribute_weight(len))
    })
}

const fn attribute_weight(name_length: usize) -> usize {
    1 + name_length / NAME_BYTES_PER_WEIGHT
}

/// The formatting elements still open, what was opened inside them, and their total weight.
#[derive(Default)]
struct OpenTags<'a> {
    names: Vec<(&'a [u8], NonZeroUsize)>,
    weight: usize,
}

impl<'a> OpenTags<'a> {
    fn push(&mut self, name: &'a [u8], weight: NonZeroUsize) {
        self.names.push((name, weight));
        self.weight = self.weight.saturating_add(weight.get());
    }

    fn pop(&mut self) -> Option<&'a [u8]> {
        let (name, weight) = self.names.pop()?;
        self.weight -= weight.get();
        Some(name)
    }

    fn holds(&self, name: &[u8]) -> bool {
        self.names
            .iter()
            .any(|(open, _)| open.eq_ignore_ascii_case(name))
    }
}

/// Whether the tags alone show that the formatting elements of `input` are plainly nested,
/// each holding only properly nested inline elements until its end tag, and light enough ones
/// are open at once. Spares ordinary markup a parse. Syntax this might read differently from
/// html5ever is a `false`.
fn keeps_formatting_closed(mut input: &[u8]) -> bool {
    let mut open = OpenTags::default();
    while let Some(at) = input.iter().position(|&b| b == b'<') {
        let after_angle = &input[at + 1..];
        let rest = match after_angle {
            [b'!', b'-', b'-', comment @ ..] => after_comment(comment),
            [b'!' | b'?', ..] => None,
            [b'/', tag @ ..] => end_tag(tag, &mut open),
            [first, ..] if first.is_ascii_alphabetic() => start_tag(after_angle, &mut open),
            _ => Some(after_angle),
        };
        let Some(rest) = rest else {
            return false;
        };
        if open.weight > MAX_OPEN_FORMATTING {
            return false;
        }
        input = rest;
    }
    true
}

/// Splits a tag name of ASCII letters and digits off `tag`.
fn split_name(tag: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = tag.iter().position(|b| !b.is_ascii_alphanumeric())?;
    let (name, rest) = tag.split_at(end);
    let ended = rest
        .first()
        .is_some_and(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'));
    (!name.is_empty() && ended).then_some((name, rest))
}

/// Reads a start tag, returning what follows it unless it leaves the plain nesting.
fn start_tag<'a>(tag: &'a [u8], open: &mut OpenTags<'a>) -> Option<&'a [u8]> {
    let (name, attributes) = split_name(tag)?;
    if contains_name_ci(ACTIVE_ELEMENTS, name) {
        return None;
    }
    let (rest, weight) = after_attributes(attributes)?;
    if contains_name_ci(FORMATTING_ELEMENTS, name) {
        // A second `a` or `nobr` closes the first one wherever it is.
        if contains_name_ci(&["a", "nobr"], name) && open.holds(name) {
            return None;
        }
        open.push(name, weight);
    } else if !open.names.is_empty() {
        if contains_name_ci(PHRASING_ELEMENTS, name) {
            open.push(name, NonZeroUsize::MIN);
        } else if !contains_name_ci(VOID_PHRASING_ELEMENTS, name) {
            return None;
        }
    }
    Some(rest)
}

/// Reads an end tag, which inside a formatting element must close the innermost element.
fn end_tag<'a>(tag: &'a [u8], open: &mut OpenTags<'_>) -> Option<&'a [u8]> {
    let (name, rest) = split_name(tag)?;
    if open
        .pop()
        .is_some_and(|innermost| !innermost.eq_ignore_ascii_case(name))
    {
        return None;
    }
    rest.trim_ascii_start().strip_prefix(b">")
}

/// What follows the `>` of a tag and the [`formatting_weight`] of an element with its
/// attributes, given what follows its name, if all between is plain attributes.
fn after_attributes(mut rest: &[u8]) -> Option<(&[u8], NonZeroUsize)> {
    let mut weight = NonZeroUsize::MIN;
    loop {
        rest = rest.trim_ascii_start();
        match rest {
            [b'>', after @ ..] => return Some((after, weight)),
            [b'/', after @ ..] => rest = after,
            _ => {
                // html5ever replaces a NUL, lengthening the name, so it ends a plain one.
                let end = rest.iter().position(|&b| {
                    b.is_ascii_whitespace()
                        || matches!(b, b'\0' | b'/' | b'>' | b'=' | b'"' | b'\'' | b'<')
                })?;
                if end == 0 {
                    return None;
                }
                weight = weight.saturating_add(attribute_weight(end));
                rest = rest[end..].trim_ascii_start();
                if let [b'=', value @ ..] = rest {
                    rest = after_value(value.trim_ascii_start())?;
                }
            }
        }
    }
}

fn after_value(value: &[u8]) -> Option<&[u8]> {
    match value {
        [quote @ (b'"' | b'\''), quoted @ ..] => {
            let end = quoted.iter().position(|b| b == quote)?;
            let after = &quoted[end + 1..];
            after
                .first()
                .is_some_and(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
                .then_some(after)
        }
        [b'>', ..] => None,
        _ => {
            let end = value
                .iter()
                .position(|&b| b.is_ascii_whitespace() || b == b'>')?;
            Some(&value[end..])
        }
    }
}

/// What follows the `-->` of a comment, given what follows its `<!--`.
fn after_comment(comment: &[u8]) -> Option<&[u8]> {
    // `<!-->` and `<!--->` are complete comments.
    if let Some(after) = comment
        .strip_prefix(b">")
        .or_else(|| comment.strip_prefix(b"->"))
    {
        return Some(after);
    }
    let end = comment.windows(3).position(|w| w == b"-->")?;
    // `--!>` ends a comment too.
    (!comment[..end].windows(4).any(|w| w == b"--!>")).then(|| &comment[end + 3..])
}

/// Finds the weight of the formatting elements the tree builder holds both open and listed as
/// active, the list it walks for each later formatting tag.
#[derive(Default)]
struct OpenFormatting {
    /// The recount that last traced each node, by node id.
    traced: RefCell<Vec<usize>>,
    weight: Cell<usize>,
    /// Weight of the formatting elements that had been created when `weight` was taken.
    created: usize,
    recounts: usize,
}

impl OpenFormatting {
    /// Whether the weight is past [`MAX_OPEN_FORMATTING`]. A recount walks every open element,
    /// and only an element created since the last one can have raised the weight, so there is
    /// none until those could have taken it past the cap.
    fn exceeds_cap(&mut self, parser: &Parser<CostSink>) -> bool {
        let created = parser.tokenizer.sink.sink.formatting_weight.get();
        if self.weight.get() + (created - self.created) <= MAX_OPEN_FORMATTING {
            return false;
        }
        self.created = created;
        self.recounts += 1;
        self.weight.set(0);
        parser.tokenizer.sink.trace_handles(self);
        self.weight.get() > MAX_OPEN_FORMATTING
    }
}

impl Tracer for OpenFormatting {
    type Handle = Handle;

    // A handle is traced once by each list that holds it.
    fn trace_handle(&self, node: &Handle) {
        let Some(weight) = node.formatting_weight else {
            return;
        };
        let mut traced = self.traced.borrow_mut();
        if node.id >= traced.len() {
            traced.resize(node.id + 1, 0);
        }
        if std::mem::replace(&mut traced[node.id], self.recounts) == self.recounts {
            self.weight.set(self.weight.get() + weight.get());
        }
    }
}

fn is_formatting(name: &QualName) -> bool {
    name.ns == ns!(html) && FORMATTING_ELEMENTS.contains(&&*name.local)
}

/// Upper bound of the cost of the tree html5ever builds from `input`, or `None` once it
/// exceeds `budget` or holds formatting elements open that weigh more than
/// [`MAX_OPEN_FORMATTING`].
fn serialization_cost(input: &str, budget: Cost) -> Option<Cost> {
    cost_within(input, budget, &mut OpenFormatting::default())
}

fn cost_within(input: &str, budget: Cost, open: &mut OpenFormatting) -> Option<Cost> {
    let mut parser = cost_parser();
    let mut rest = input;
    while !rest.is_empty() {
        let (chunk, tail) = rest.split_at(rest.floor_char_boundary(CHUNK_LEN));
        parser.process(StrTendril::from_slice(chunk));
        if parser.tokenizer.sink.sink.running_cost().exceeds(budget) || open.exceeds_cap(&parser) {
            return None;
        }
        rest = tail;
    }
    Some(parser.finish()).filter(|cost| !cost.exceeds(budget))
}

fn cost_parser() -> Parser<CostSink> {
    parse_fragment(
        CostSink::new(),
        ParseOpts::default(),
        QualName::new(None, ns!(html), local_name!("div")),
        vec![],
        false,
    )
}

/// Ammonia drops these elements together with their content.
fn is_dropped_tag(name: &QualName) -> bool {
    matches!(name.local, local_name!("script") | local_name!("style"))
}

const fn is_special(byte: u8) -> bool {
    matches!(byte, b'&' | 0xC2)
}

/// Streaming serializer cost of one text node, which only ever grows at its end.
#[derive(Default)]
struct TextCost {
    len: u64,
    open_count: u64,
    open_position_sum: u64,
    closed: u64,
}

impl TextCost {
    fn push(&mut self, text: &str) {
        for byte in text.bytes() {
            if is_special(byte) {
                self.open_count += 1;
                self.open_position_sum = self.open_position_sum.saturating_add(self.len);
            } else if matches!(byte, b'<' | b'>') {
                self.closed = self.total();
                self.open_count = 0;
                self.open_position_sum = 0;
            }
            self.len += 1;
        }
    }

    /// Cost if the text ended here: every open special rescans up to this point.
    const fn total(&self) -> u64 {
        let open = self
            .open_count
            .saturating_mul(self.len)
            .saturating_sub(self.open_position_sum);
        self.closed.saturating_add(open)
    }
}

enum NodeKind {
    Document,
    Element {
        name: Rc<QualName>,
        attrs: Vec<Attribute>,
        template_contents: Option<usize>,
        mathml_integration_point: bool,
    },
    Text(TextCost),
    Other,
}

struct Node {
    kind: NodeKind,
    parent: Option<usize>,
    prev: Option<usize>,
    next: Option<usize>,
    first_child: Option<usize>,
    last_child: Option<usize>,
}

/// Arena of the parsed tree; an index is stable for the life of the parse.
struct Arena(Vec<Node>);

impl Arena {
    fn add(&mut self, kind: NodeKind) -> usize {
        self.0.push(Node {
            kind,
            parent: None,
            prev: None,
            next: None,
            first_child: None,
            last_child: None,
        });
        self.0.len() - 1
    }

    fn unlink(&mut self, id: usize) {
        let Node {
            parent, prev, next, ..
        } = self.0[id];
        let Some(parent) = parent else {
            return;
        };
        match prev {
            Some(prev) => self.0[prev].next = next,
            None => self.0[parent].first_child = next,
        }
        match next {
            Some(next) => self.0[next].prev = prev,
            None => self.0[parent].last_child = prev,
        }
        let node = &mut self.0[id];
        (node.parent, node.prev, node.next) = (None, None, None);
    }

    /// Links a parentless `child` under `parent`, before `before` or else last.
    fn link(&mut self, parent: usize, child: usize, before: Option<usize>) {
        let prev = before.map_or(self.0[parent].last_child, |before| self.0[before].prev);
        match prev {
            Some(prev) => self.0[prev].next = Some(child),
            None => self.0[parent].first_child = Some(child),
        }
        match before {
            Some(before) => self.0[before].prev = Some(child),
            None => self.0[parent].last_child = Some(child),
        }
        let node = &mut self.0[child];
        (node.parent, node.prev, node.next) = (Some(parent), prev, before);
    }

    fn is_dropped(&self, id: usize) -> bool {
        matches!(&self.0[id].kind, NodeKind::Element { name, .. } if is_dropped_tag(name))
    }

    /// Inserts `child` and returns by how much the cost of serialized text grew.
    fn insert(&mut self, parent: usize, child: NodeOrText<Handle>, before: Option<usize>) -> u64 {
        match child {
            NodeOrText::AppendNode(handle) => {
                self.unlink(handle.id);
                self.link(parent, handle.id, before);
                0
            }
            NodeOrText::AppendText(text) => {
                let growth = self.append_text(parent, &text, before);
                if self.is_dropped(parent) { 0 } else { growth }
            }
        }
    }

    fn append_text(&mut self, parent: usize, text: &str, before: Option<usize>) -> u64 {
        let left = before.map_or(self.0[parent].last_child, |before| self.0[before].prev);
        if let Some(left) = left
            && let NodeKind::Text(cost) = &mut self.0[left].kind
        {
            let old = cost.total();
            cost.push(text);
            return cost.total() - old;
        }
        let mut cost = TextCost::default();
        cost.push(text);
        let total = cost.total();
        let id = self.add(NodeKind::Text(cost));
        self.link(parent, id, before);
        total
    }

    /// Cost of everything reachable from the document that ammonia would serialize.
    fn cost(&self) -> u64 {
        let mut memo = HashMap::new();
        let mut total = 0u64;
        let mut stack = vec![0];
        while let Some(id) = stack.pop() {
            let node = &self.0[id];
            let cost = match &node.kind {
                NodeKind::Text(text) => text.total(),
                NodeKind::Element {
                    name,
                    attrs,
                    template_contents,
                    ..
                } => {
                    if is_dropped_tag(name) {
                        continue;
                    }
                    stack.extend(*template_contents);
                    attrs.iter().fold(1u64, |sum, attr| {
                        sum.saturating_add(memoized(&attr.value, &mut memo, rescan_cost))
                    })
                }
                NodeKind::Document | NodeKind::Other => 0,
            };
            total = total.saturating_add(cost);
            let mut child = node.first_child;
            while let Some(id) = child {
                stack.push(id);
                child = self.0[id].next;
            }
        }
        total
    }
}

/// `scan` of `value`, run once per buffer for long values: elements may share one.
fn memoized(value: &StrTendril, memo: &mut ValueMemo, scan: fn(&str) -> u64) -> u64 {
    if value.len() < MEMO_MIN_LEN {
        return scan(value);
    }
    *memo
        .entry((value.as_ptr(), value.len()))
        .or_insert_with(|| scan(value))
}

/// Bytes the serializer rescans for an attribute value: `specials * len`.
fn rescan_cost(value: &str) -> u64 {
    let specials = value.bytes().filter(|&b| is_special(b)).count() as u64;
    specials.saturating_mul(value.len() as u64)
}

/// Bytes the serializer writes for an attribute value.
fn serialized_len(value: &str) -> u64 {
    let len: usize = value
        .chars()
        .map(|c| match c {
            '&' => "&amp;".len(),
            '"' => "&quot;".len(),
            '<' | '>' => "&lt;".len(),
            '\u{a0}' => "&nbsp;".len(),
            _ => c.len_utf8(),
        })
        .sum();
    len as u64
}

#[derive(Clone)]
struct Handle {
    id: usize,
    name: Option<Rc<QualName>>,
    /// Set for formatting elements only.
    formatting_weight: Option<NonZeroUsize>,
}

impl Handle {
    const fn unnamed(id: usize) -> Self {
        Self {
            id,
            name: None,
            formatting_weight: None,
        }
    }
}

/// Name reported for a node that is not an element; the tree builder never asks for one.
static NO_NAME: LazyLock<QualName> = LazyLock::new(|| QualName::new(None, ns!(), local_name!("")));

struct CostSink {
    arena: RefCell<Arena>,
    /// Running cost of serialized text. It only grows, so it can end the parse early.
    text_cost: Cell<u64>,
    /// Markup of every element created so far.
    markup: Cell<u64>,
    /// Weight of the formatting elements created so far.
    formatting_weight: Cell<usize>,
    lengths: RefCell<ValueMemo>,
}

impl CostSink {
    fn new() -> Self {
        let mut arena = Arena(Vec::new());
        arena.add(NodeKind::Document);
        Self {
            arena: RefCell::new(arena),
            text_cost: Cell::new(0),
            markup: Cell::new(0),
            formatting_weight: Cell::new(0),
            lengths: RefCell::default(),
        }
    }

    const fn running_cost(&self) -> Cost {
        Cost {
            rescans: self.text_cost.get(),
            markup: self.markup.get(),
        }
    }

    /// Counts the tags and attributes a new element is serialized with.
    fn charge(&self, name: &QualName, attrs: &[Attribute]) {
        let lengths = &mut *self.lengths.borrow_mut();
        // ` name="value"`
        let attribute = |name: &str, value: u64| (name.len() as u64 + 4).saturating_add(value);
        let rel = if name.local == local_name!("a") {
            attribute("rel", LINK_REL.len() as u64)
        } else {
            0
        };
        // `<name></name>`
        let tags = 2 * name.local.len() as u64 + 5 + rel;
        let markup = attrs.iter().fold(tags, |sum, attr| {
            let value = memoized(&attr.value, lengths, serialized_len);
            sum.saturating_add(attribute(&attr.name.local, value))
        });
        self.markup.set(self.markup.get().saturating_add(markup));
    }

    fn add(&self, kind: NodeKind) -> Handle {
        Handle::unnamed(self.arena.borrow_mut().add(kind))
    }

    fn count(&self, growth: u64) {
        self.text_cost
            .set(self.text_cost.get().saturating_add(growth));
    }
}

impl TreeSink for CostSink {
    type Handle = Handle;
    type Output = Cost;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> Cost {
        Cost {
            markup: self.markup.get(),
            rescans: self.arena.into_inner().cost(),
        }
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> Handle {
        Handle::unnamed(0)
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        match self.arena.borrow().0[target.id].kind {
            NodeKind::Element {
                template_contents: Some(id),
                ..
            } => Handle::unnamed(id),
            _ => target.clone(),
        }
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        x.id == y.id
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> ExpandedName<'a> {
        target.name.as_deref().unwrap_or(&NO_NAME).expanded()
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Handle {
        self.charge(&name, &attrs);
        let weight = is_formatting(&name)
            .then(|| formatting_weight(attrs.iter().map(|attr| attr.name.local.len())));
        if let Some(weight) = weight {
            let created = self.formatting_weight.get();
            self.formatting_weight
                .set(created.saturating_add(weight.get()));
        }
        let name = Rc::new(name);
        let mut arena = self.arena.borrow_mut();
        let template_contents = flags.template.then(|| arena.add(NodeKind::Document));
        let id = arena.add(NodeKind::Element {
            name: Rc::clone(&name),
            attrs,
            template_contents,
            mathml_integration_point: flags.mathml_annotation_xml_integration_point,
        });
        Handle {
            id,
            name: Some(name),
            formatting_weight: weight,
        }
    }

    fn create_comment(&self, _text: StrTendril) -> Handle {
        self.add(NodeKind::Other)
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Handle {
        self.add(NodeKind::Other)
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        let growth = self.arena.borrow_mut().insert(parent.id, child, None);
        self.count(growth);
    }

    fn append_before_sibling(&self, sibling: &Handle, child: NodeOrText<Handle>) {
        let mut arena = self.arena.borrow_mut();
        if let Some(parent) = arena.0[sibling.id].parent {
            let growth = arena.insert(parent, child, Some(sibling.id));
            self.count(growth);
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        prev_element: &Handle,
        child: NodeOrText<Handle>,
    ) {
        let has_parent = self.arena.borrow().0[element.id].parent.is_some();
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        _name: StrTendril,
        _public_id: StrTendril,
        _system_id: StrTendril,
    ) {
        let doctype = self.add(NodeKind::Other);
        self.append(&self.get_document(), NodeOrText::AppendNode(doctype));
    }

    fn add_attrs_if_missing(&self, target: &Handle, attrs: Vec<Attribute>) {
        if let NodeKind::Element {
            attrs: existing, ..
        } = &mut self.arena.borrow_mut().0[target.id].kind
        {
            let names: HashSet<QualName> = existing.iter().map(|a| a.name.clone()).collect();
            existing.extend(attrs.into_iter().filter(|a| !names.contains(&a.name)));
        }
    }

    fn remove_from_parent(&self, target: &Handle) {
        self.arena.borrow_mut().unlink(target.id);
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let mut arena = self.arena.borrow_mut();
        while let Some(child) = arena.0[node.id].first_child {
            arena.unlink(child);
            arena.link(new_parent.id, child, None);
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &Handle) -> bool {
        matches!(
            self.arena.borrow().0[target.id].kind,
            NodeKind::Element {
                mathml_integration_point: true,
                ..
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_budget_stays_spent_after_the_first_refusal() {
        let budget = UrlBudget::new("0123456789");
        assert!(budget.admits("http://example.com/"));
        assert!(!budget.is_spent());
        assert!(!budget.admits(&"a".repeat(1_000)));
        assert!(budget.is_spent());
        assert!(!budget.admits("a"));
    }
    use markup5ever_rcdom::{Handle as DomHandle, NodeData, RcDom};
    use proptest::prelude::*;

    /// The check of a value that was not rewritten.
    fn within_serializer_budget(input: &str) -> bool {
        super::within_serializer_budget(input, input)
    }

    const UNLIMITED: Cost = Cost {
        rescans: u64::MAX,
        markup: u64::MAX,
    };

    fn rescans(input: &str) -> Option<u64> {
        serialization_cost(input, UNLIMITED).map(|cost| cost.rescans)
    }

    /// The same cost computed from a real DOM of the same input and context.
    fn dom_cost(input: &str) -> u64 {
        let dom: RcDom = parse_fragment(
            RcDom::default(),
            ParseOpts::default(),
            QualName::new(None, ns!(html), local_name!("div")),
            vec![],
            false,
        )
        .one(input);
        let mut total = 0;
        // `dom` must outlive the walk: dropping an rcdom node empties its descendants.
        let mut stack: Vec<DomHandle> = vec![dom.document.clone()];
        while let Some(node) = stack.pop() {
            match &node.data {
                NodeData::Text { contents } => {
                    let mut cost = TextCost::default();
                    cost.push(&contents.borrow());
                    total += cost.total();
                }
                NodeData::Element {
                    name,
                    attrs,
                    template_contents,
                    ..
                } => {
                    if matches!(name.local, local_name!("script") | local_name!("style")) {
                        continue;
                    }
                    stack.extend(template_contents.borrow().iter().cloned());
                    total += 1;
                    for attr in attrs.borrow().iter() {
                        let specials = attr.value.bytes().filter(|&b| is_special(b)).count();
                        total += (specials * attr.value.len()) as u64;
                    }
                }
                _ => {}
            }
            stack.extend(node.children.borrow().iter().cloned());
        }
        drop(dom);
        total
    }

    // No fragment may carry `selected`: see `the_oracle_does_not_clone_a_selected_option_yet`.
    const FRAGMENTS: &[&str] = &[
        "&",
        "& ",
        "&amp;",
        "&lt;",
        "&nbsp;",
        "&NotEqualTilde;",
        "\u{ab}",
        "\u{a9}",
        "\u{a0}",
        "<",
        ">",
        " ",
        "x",
        "\n",
        "<p>",
        "</p>",
        "<b>",
        "</b>",
        "<b title=\"&&\u{ab}\">",
        "<a href='?a&b'>",
        "</a>",
        "<i>",
        "<span>",
        "</span>",
        "<div>",
        "</div>",
        "<li>",
        "</li>",
        "<ul>",
        "<h2>",
        "</h2>",
        "<br>",
        "</br>",
        "<table>",
        "</table>",
        "<tbody>",
        "</tbody>",
        "<tr>",
        "</tr>",
        "<td>",
        "</td>",
        "<th>",
        "<caption>",
        "<colgroup>",
        "<col>",
        "<select>",
        "</select>",
        "<option>",
        "<optgroup>",
        "<selectedcontent>",
        "<button>",
        "<template>",
        "</template>",
        "<svg>",
        "</svg>",
        "<math>",
        "<mi>",
        "<annotation-xml encoding='text/html'>",
        "<foreignObject>",
        "<nobr>",
        "<form>",
        "</form>",
        "<frameset>",
        "<head>",
        "<body a='&'>",
        "<html b='&'>",
        "<image>",
        "<isindex>",
        "<plaintext>",
        "<textarea>",
        "</textarea>",
        "<title>",
        "</title>",
        "<script>",
        "</script>",
        "<style>",
        "</style>",
        "<iframe>",
        "<noscript>",
        "<xmp>",
        "</x>",
        "<x>",
        "</>",
        "</3>",
        "<!x>",
        "<?x>",
        "<!--",
        "-->",
        "<!---->",
        "<![CDATA[",
        "]]>",
        "\0",
    ];

    fn soup() -> impl Strategy<Value = String> {
        proptest::collection::vec(proptest::sample::select(FRAGMENTS), 0..60)
            .prop_map(|parts| parts.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        #[test]
        fn sink_cost_equals_the_cost_of_a_real_dom(input in soup()) {
            prop_assert_eq!(rescans(&input), Some(dom_cost(&input)));
        }
    }

    #[test]
    fn sink_cost_equals_the_dom_cost_on_merging_shapes() {
        for input in [
            "<p>& & &",
            "<table>&x<tr>&y<!---->&z</table>",
            "<p><b title=\"&&\"></p><p>x</p><p>y</p>",
            "<b><p>&</b>&</p>",
            "<table><tr><td></tr><!---->&",
            "<select><option>&<x>&</select>",
            "<template><td>&</template>&",
            "<html a='&'><html a='&&' c='&&&'>",
            "<b><p>&&</b>&&",
            "<math><annotation-xml encoding='text/html'><p>&</p>&</math>&",
        ] {
            assert_eq!(rescans(input), Some(dom_cost(input)), "{input}");
        }
    }

    /// `RcDom` means to copy a selected option into `<selectedcontent>`, which ammonia's DOM
    /// and the sink never do, but 0.40.1 looks for the target on the `<select>` itself (#728).
    /// A failure here after an upgrade means the oracle began cloning, not that the sink is
    /// wrong.
    #[test]
    fn the_oracle_does_not_clone_a_selected_option_yet() {
        let input = "<select><button><selectedcontent></selectedcontent></button>\
                     <option selected>&&&</option></select>";
        assert_eq!(rescans(input), Some(dom_cost(input)));
    }

    #[test]
    fn running_cost_counts_only_the_text_ammonia_keeps() {
        for (input, expected) in [
            ("<p>& & &</p>", 9),
            ("<p>&amp;&amp;&amp;</p>", 6),
            ("<table>&&</table>", 3),
            ("<script>&&&</script>", 0),
            ("<style>&&&</style>", 0),
        ] {
            let mut parser = cost_parser();
            parser.process(StrTendril::from_slice(input));
            assert_eq!(
                parser.tokenizer.sink.sink.text_cost.get(),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn markup_charges_every_element_with_its_attributes() {
        // The fragment's `div` context and `html` root are 24, `<p></p>` is 7 and
        // `<b id="1"></b>` is 14.
        let cost = serialization_cost("<p><b id=1>x</b></p>", UNLIMITED);
        assert_eq!(cost.map(|cost| cost.markup), Some(24 + 7 + 14));
    }

    #[test]
    fn markup_past_its_budget_is_refused() {
        let budget = |markup| Cost {
            rescans: u64::MAX,
            markup,
        };
        assert!(serialization_cost("<p>x</p>", budget(31)).is_some());
        assert_eq!(serialization_cost("<p>x</p>", budget(30)), None);
    }

    #[test]
    fn budgets_grow_with_the_input_above_a_floor() {
        let long = Cost::budget_for(&"x".repeat(1_000));
        assert_eq!((long.rescans, long.markup), (256_000, 16_000));
        assert_eq!(Cost::budget_for("x").markup, MARKUP_FLOOR);
    }

    fn distinct_formatting(count: usize) -> String {
        Vec::from_fn(count, |i| format!("<b id={i}>")).concat()
    }

    #[test]
    fn open_formatting_is_capped() {
        // Each element weighs two: itself and its `id`.
        let allowed = distinct_formatting(MAX_OPEN_FORMATTING / 2);
        assert!(keeps_formatting_closed(allowed.as_bytes()));
        assert!(within_serializer_budget(&allowed));
        assert!(serialization_cost(&allowed, UNLIMITED).is_some());
        // A closed element past the cap forces a recount that finds the cap, no more.
        let at_cap = format!("{allowed}<i></i>");
        assert!(serialization_cost(&at_cap, UNLIMITED).is_some());
        let over = distinct_formatting(MAX_OPEN_FORMATTING / 2 + 1);
        assert!(!within_serializer_budget(&over));
        assert_eq!(serialization_cost(&over, UNLIMITED), None);
    }

    #[test]
    fn open_elements_are_recounted_only_when_new_ones_could_pass_the_cap() {
        let recounts = |input: &str| {
            let mut open = OpenFormatting::default();
            assert!(cost_within(input, UNLIMITED, &mut open).is_some());
            open.recounts
        };
        assert_eq!(recounts(&distinct_formatting(MAX_OPEN_FORMATTING / 2)), 0);
        // Identical elements stay open but only three are listed, so each recount leaves
        // room for about a cap's worth of new ones, and text creates none.
        let identical = "<b>".repeat(2 * MAX_OPEN_FORMATTING);
        let text = "x".repeat(100 * CHUNK_LEN);
        assert_eq!(recounts(&identical), 1);
        assert_eq!(recounts(&(identical + &text)), 1);
        assert_eq!(recounts(&"<p></p>".repeat(2 * MAX_OPEN_FORMATTING)), 0);
    }

    #[test]
    fn attributes_weigh_on_the_formatting_cap() {
        let element = |attributes: usize| {
            format!(
                "<b{}>",
                Vec::from_fn(attributes, |i| format!(" a{i}")).concat()
            )
        };
        let at_cap = element(MAX_OPEN_FORMATTING - 1);
        assert!(keeps_formatting_closed(at_cap.as_bytes()));
        assert!(serialization_cost(&at_cap, UNLIMITED).is_some());
        let over = element(MAX_OPEN_FORMATTING);
        assert!(!keeps_formatting_closed(over.as_bytes()));
        assert_eq!(serialization_cost(&over, UNLIMITED), None);
    }

    #[test]
    fn attribute_names_weigh_on_the_formatting_cap() {
        let element = |length: usize| format!("<b {}>", "n".repeat(length));
        // The element and the attribute weigh one each.
        let at_cap = element(64 * (MAX_OPEN_FORMATTING - 1) - 1);
        assert!(keeps_formatting_closed(at_cap.as_bytes()));
        assert!(serialization_cost(&at_cap, UNLIMITED).is_some());
        let over = element(64 * (MAX_OPEN_FORMATTING - 1));
        assert!(!keeps_formatting_closed(over.as_bytes()));
        assert_eq!(serialization_cost(&over, UNLIMITED), None);
    }

    #[test]
    fn a_nul_in_an_attribute_name_is_left_to_the_parser() {
        // html5ever replaces it, which makes the name longer than it is written.
        assert!(!keeps_formatting_closed(b"<b a\0></b>"));
        assert!(!keeps_formatting_closed(b"<b a\0=1></b>"));
    }

    #[test]
    fn ordinary_markup_stays_under_the_formatting_cap() {
        let count = 2 * MAX_OPEN_FORMATTING;
        let numbered = |make: fn(usize) -> String| Vec::from_fn(count, make).concat();
        let cells = numbered(|i| format!("<tr><td><font id={i}>x</td>"));
        for (case, input) in [
            numbered(|i| format!("<p><a href=/{i}>x</a> <b id={i}>y</b></p>")),
            numbered(|_| "<p><font size=2><b><i>x</p>".to_string()),
            numbered(|i| format!("<p><a name={i}>x</p>")),
            numbered(|_| "<b>".to_string()),
            format!("<table>{cells}</table>"),
        ]
        .into_iter()
        .enumerate()
        {
            // The reference makes the fragment take the parse.
            assert!(within_serializer_budget(&(input + "&amp;")), "case {case}");
        }
    }

    #[test]
    fn budget_is_exceeded_only_past_each_limit() {
        let budget = Cost {
            rescans: 1,
            markup: 2,
        };
        assert!(!budget.exceeds(budget));
        for over in [
            Cost {
                rescans: 2,
                ..budget
            },
            Cost {
                markup: 3,
                ..budget
            },
        ] {
            assert!(over.exceeds(budget), "{over:?}");
        }
    }

    #[test]
    fn formatting_start_tags_are_told_from_longer_names_and_end_tags() {
        for after in ["b>", "B id=1>", "font\t>", "a/>", "nobr\n", "strong"] {
            assert!(opens_formatting_element(after.as_bytes()), "{after:?}");
        }
        for after in ["br>", "body>", "/b>", "abbr>", "em-x>", "", "fon"] {
            assert!(!opens_formatting_element(after.as_bytes()), "{after:?}");
        }
    }

    fn formatting_elements_created(input: &str) -> usize {
        let mut parser = cost_parser();
        parser.process(StrTendril::from_slice(input));
        let arena = parser.tokenizer.sink.sink.arena.borrow();
        arena
            .0
            .iter()
            .filter(|node| {
                matches!(&node.kind, NodeKind::Element { name, .. }
                    if FORMATTING_ELEMENTS.contains(&&*name.local))
            })
            .count()
    }

    fn formatting_openers(input: &str) -> usize {
        input
            .match_indices('<')
            .filter(|(at, _)| opens_formatting_element(&input.as_bytes()[at + 1..]))
            .count()
    }

    const TAGS: &[&str] = &[
        "x",
        " ",
        "<b>",
        "</b>",
        "<B\tid=1>",
        "<i/>",
        "</i >",
        "<a href=x/>",
        "<a title='</a>'>",
        "</a>",
        "<nobr>",
        "</nobr>",
        "<span class=\"<p>\">",
        "</span>",
        "<br>",
        "</br>",
        "<img alt=\">\">",
        "<p>",
        "</p>",
        "<div>",
        "</div>",
        "<li>",
        "<h2>",
        "<table>",
        "</table>",
        "<tr>",
        "<td>",
        "<caption>",
        "<colgroup>",
        "<select>",
        "</select>",
        "<option>",
        "<form>",
        "</form>",
        "<button>",
        "<object>",
        "<hr>",
        "<frameset>",
        "<template>",
        "<svg>",
        "<textarea>",
        "</textarea>",
        "<!--",
        "-->",
        "--!>",
        "<!-->",
        "<!x>",
        "<?",
        "</ ",
        "<",
        ">",
        "=",
        "\"",
        "'",
    ];

    /// The few tags whose combinations close elements implicitly, drawn often enough to meet.
    const NESTING_TAGS: &[&str] = &[
        "x", "<p>", "</p>", "<b>", "</b>", "<a>", "</a>", "<div>", "</div>", "<span>", "</span>",
    ];

    fn markup() -> impl Strategy<Value = String> {
        let tag = prop_oneof![
            3 => proptest::sample::select(NESTING_TAGS),
            1 => proptest::sample::select(TAGS),
        ];
        proptest::collection::vec(tag, 0..14).prop_map(|parts| parts.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16_384))]

        #[test]
        fn plainly_nested_formatting_is_built_as_written(input in markup()) {
            if keeps_formatting_closed(input.as_bytes()) {
                prop_assert!(formatting_elements_created(&input) <= formatting_openers(&input));
            }
        }
    }

    /// Shapes aimed at the pre-flight skip: decoding that grows text, foster parenting and end
    /// tags that create elements.
    const SKIP_FRAGMENTS: &[&str] = &[
        "&nGt;",
        "&#129;",
        "&#38;",
        "&amp",
        "\0",
        "\"",
        "<table>&",
        "<table><td>\u{a0}",
        "<tr>&",
        "</p>",
        "</br>",
        "<a>",
        "<x y='\0&nGt;'>",
        "<pre>\n",
    ];

    const RUN_UNITS: &[&str] = &["&", "&nGt;", "\0", "\u{a0}", "\"", "x"];

    const INLINE_NAMES: &[&str] = &["a", "b", "i", "em", "font", "nobr", "code", "span", "q"];

    fn one_of(set: &'static [&'static str]) -> impl Strategy<Value = String> {
        proptest::sample::select(set).prop_map(str::to_owned)
    }

    fn long_run() -> impl Strategy<Value = String> {
        (one_of(RUN_UNITS), one_of(RUN_UNITS), 1..80usize)
            .prop_map(|(head, unit, count)| head + &unit.repeat(count))
    }

    fn part() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => one_of(FRAGMENTS),
            4 => one_of(SKIP_FRAGMENTS),
            2 => one_of(NESTING_TAGS),
            1 => long_run(),
            1 => long_run().prop_map(|run| format!("<x a='{run}'>")),
        ]
    }

    /// A part that opens no formatting element.
    fn unformatted_part() -> impl Strategy<Value = String> {
        part().prop_map(|part| {
            if formatting_openers(&part) == 0 {
                part
            } else {
                String::new()
            }
        })
    }

    /// Properly nested inline elements, attributes and text full of specials.
    fn inline_tree() -> impl Strategy<Value = String> {
        let leaf = prop_oneof![one_of(RUN_UNITS), one_of(&["<br>", "&#129;"]), long_run()];
        leaf.prop_recursive(3, 12, 3, |inner| {
            (
                one_of(INLINE_NAMES),
                long_run(),
                proptest::collection::vec(inner, 0..3),
            )
                .prop_map(|(name, value, children)| {
                    format!("<{name} t='{value}'>{}</{name}>", children.concat())
                })
        })
    }

    fn concatenated(part: impl Strategy<Value = String>) -> impl Strategy<Value = String> {
        proptest::collection::vec(part, 0..20).prop_map(|parts| parts.concat())
    }

    fn skip_candidate() -> impl Strategy<Value = String> {
        prop_oneof![
            concatenated(part()),
            concatenated(unformatted_part()),
            concatenated(prop_oneof![inline_tree(), unformatted_part()]),
        ]
    }

    /// At least 16384 cases; `PROPTEST_CASES` can raise the number.
    fn many_cases() -> ProptestConfig {
        let default = ProptestConfig::default();
        ProptestConfig {
            cases: default.cases.max(16_384),
            ..default
        }
    }

    proptest! {
        #![proptest_config(many_cases())]

        /// The lemma behind the pre-flight skip, without its threshold on the specials.
        #[test]
        fn cost_without_clones_is_bounded_by_the_specials(input in skip_candidate()) {
            if formatting_openers(&input) == 0 || keeps_formatting_closed(input.as_bytes()) {
                let specials: u64 = input
                    .bytes()
                    .map(|byte| match byte {
                        b'&' => 2,
                        0xC2 => 1,
                        _ => 0,
                    })
                    .sum();
                let len = input.len() as u64;
                let bound = 3 * specials * len + len + 4;
                let cost = serialization_cost(&input, UNLIMITED);
                prop_assert!(
                    cost.is_some_and(|cost| cost.rescans <= bound
                        && cost.markup <= Cost::budget_for(&input).markup),
                    "{cost:?}, bound {bound}"
                );
                prop_assert!(dom_cost(&input) <= bound);
            }
        }
    }

    proptest! {
        #![proptest_config(many_cases())]

        #[test]
        fn a_skipped_preflight_would_have_accepted(input in skip_candidate()) {
            // Zero bytes allow no step at all, not even the one for the `html` root.
            if !input.is_empty() && needs_no_preflight(&input, &input) {
                prop_assert!(serialization_cost(&input, Cost::budget_for(&input)).is_some());
            }
        }
    }

    #[test]
    fn preflight_is_skipped_up_to_the_special_limit() {
        // The tag keeps the tagless shortcut out of it.
        let ampersands = format!("<p>{}", "&".repeat(32));
        let no_break_spaces = format!("<p>{}", "\u{a0}".repeat(64));
        for input in [&ampersands, &no_break_spaces] {
            assert!(needs_no_preflight(input, input), "{input}");
            let over = format!("{input}\u{a0}");
            assert!(!needs_no_preflight(&over, &over), "{over}");
        }
    }

    #[test]
    fn preflight_is_skipped_for_plainly_nested_formatting() {
        for input in [
            "<p><b>x</b></p>",
            "<p><a href=/x><em>a &amp; b</em></a></p>",
        ] {
            assert!(needs_no_preflight(input, input), "{input}");
        }
    }

    #[test]
    fn a_rewritten_value_with_specials_is_parsed() {
        assert!(!needs_no_preflight("<p>&amp;", "<p>&"));
        assert!(needs_no_preflight("<p>x", "<p>"));
    }

    #[test]
    fn cloned_formatting_is_parsed_and_rejected_below_the_special_limit() {
        let input = format!(
            "<p><b title=\"{}{}\"></p>{}",
            "&".repeat(32),
            "x".repeat(1_000),
            "<p>x</p>".repeat(200)
        );
        assert!(!needs_no_preflight(&input, &input));
        assert!(!within_serializer_budget(&input));
    }

    #[test]
    fn ordinary_inline_markup_is_plainly_nested() {
        for input in [
            "<p>a <a href=\"/x?q='>'\" rel=me><em>b</em></a> <STRONG><span class='c'>d</span></STRONG></p>",
            "<!-- wp:p --><p><a href=/c><img src=i.png alt=\"\" /></a><br/>1 < 2</p><!---->",
            "<div><b>a<br>b</b ></div><p>unmatched</i></p><!--> <i>x</i>",
            "<a href=/s?q=\"x\">y</a>",
            "<b a=x\"y>z</b>",
        ] {
            assert!(keeps_formatting_closed(input.as_bytes()), "{input}");
        }
    }

    #[test]
    fn formatting_that_is_not_plainly_nested_is_parsed() {
        for input in [
            "<p><b>a</p>",
            "<b><div></div></b>",
            "<b><i></b></i>",
            "<a><a></a></a>",
            "<nobr><nobr></nobr></nobr>",
            "<span><b></span></b>",
            "<b><table></table></b>",
            "<title><!--</title><b><p></b>",
            "<!x><b></b>",
            "<?x><b></b>",
            "</ x><b></b>",
            "<!--a--!><p><b></p>-->",
            "<!--",
            "<b\u{0}></b>",
            "<b a=\"1\"b></b>",
            "<b \"></b>",
            "<b a=></b>",
            "<b </b>",
        ] {
            assert!(!keeps_formatting_closed(input.as_bytes()), "{input:?}");
        }
    }

    #[test]
    fn markup_charges_what_the_serializer_writes() {
        let input = "<a title='\"&amp;&lt;&gt;&nbsp;x'>y</a>";
        let cost = serialization_cost(input, UNLIMITED);
        // 24 for the fragment's own elements; the text `y` is not markup.
        let written = crate::util::sanitize::sanitize_html(input).len() - 1;
        assert_eq!(cost.map(|cost| cost.markup), Some(24 + written as u64));
    }

    #[test]
    fn only_long_attribute_values_are_memoized() {
        let mut memo = HashMap::new();
        let short = StrTendril::from("&".repeat(MEMO_MIN_LEN - 1).as_str());
        assert_eq!(memoized(&short, &mut memo, rescan_cost), 63 * 63);
        assert!(memo.is_empty());
        let long = StrTendril::from("&".repeat(MEMO_MIN_LEN).as_str());
        assert_eq!(memoized(&long, &mut memo, rescan_cost), 64 * 64);
        assert_eq!(memo.len(), 1);
    }

    #[test]
    fn budget_rejects_long_special_runs_without_markup() {
        for special in ["& ", "\u{ab} "] {
            assert!(!within_serializer_budget(&special.repeat(4_000)));
            assert!(!within_serializer_budget(&format!(
                "<p>{}",
                special.repeat(4_000)
            )));
        }
    }

    #[test]
    fn budget_ignores_the_text_of_dropped_elements() {
        let input = format!("<script>{}</script>", "& ".repeat(4_000));
        assert!(within_serializer_budget(&input));
    }

    #[test]
    fn text_cost_is_the_rescan_distance_to_the_next_angle_bracket() {
        let mut cost = TextCost::default();
        cost.push("&ab<&");
        assert_eq!(cost.total(), 3 + 1);
    }

    #[test]
    fn feeding_in_chunks_does_not_change_the_cost() {
        let input = "<p>\u{ab}x&amp;</p>\r\n".repeat(CHUNK_LEN / 4);
        assert_eq!(rescans(&input), Some(dom_cost(&input)));
    }

    #[test]
    fn budget_accepts_ordinary_markup_and_rejects_long_special_runs() {
        assert!(within_serializer_budget(
            &"<tr><td>&nbsp;a&amp;b</td></tr>".repeat(500)
        ));
        assert!(!within_serializer_budget(&format!(
            "<p>{}",
            "& ".repeat(4_000)
        )));
    }

    #[test]
    fn budget_counts_attributes_cloned_into_every_paragraph() {
        let input = format!(
            "<p><b title=\"{}\"></p>{}",
            "&".repeat(1_000),
            "<p>x</p>".repeat(200)
        );
        assert!(!within_serializer_budget(&input));
    }
}
