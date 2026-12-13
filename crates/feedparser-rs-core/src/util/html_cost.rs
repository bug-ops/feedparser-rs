//! Exact pre-flight of the work the HTML serializer will do on a fragment.
//!
//! html5ever's serializer rescans up to the next `<`, `>` or end of the text node for
//! every `&` and `0xC2` byte, so serializing is quadratic in long text runs (#684). Which
//! bytes end up in one text node depends on the tree builder, so the fragment is parsed
//! with a sink that keeps only the tree shape and a running cost per text node.
//!
//! The sink mirrors the DOM ammonia builds (`ammonia::rcdom`), in the same `div` context:
//! adjacent appended text merges, moved nodes never do.

use html5ever::interface::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, ExpandedName, ParseOpts, QualName, local_name, ns, parse_fragment};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

/// Serializer steps allowed per input byte.
const COST_PER_INPUT_BYTE: u64 = 256;

/// Bytes handed to the parser between two looks at the cost, so that an over-budget
/// fragment is not parsed to its end.
const CHUNK_LEN: usize = 4096;

/// Attribute values below this length are scanned again rather than memoized.
const MEMO_MIN_LEN: usize = 64;

/// Whether serializing `input` after sanitization stays linear in its length.
pub(super) fn within_serializer_budget(input: &str) -> bool {
    let (mut ampersands, mut lead_bytes, mut has_tag_open) = (0u64, 0u64, false);
    for byte in input.bytes() {
        match byte {
            b'&' => ampersands += 1,
            0xC2 => lead_bytes += 1,
            b'<' => has_tag_open = true,
            _ => {}
        }
    }
    // A reference yields at most two code points, hence two specials per `&`.
    let specials = ampersands.saturating_mul(2).saturating_add(lead_bytes);
    if specials == 0 || (!has_tag_open && specials <= COST_PER_INPUT_BYTE) {
        return true;
    }
    serialization_cost(
        input,
        COST_PER_INPUT_BYTE.saturating_mul(input.len() as u64),
    )
    .is_some()
}

/// Upper bound of the serializer's work on the tree html5ever builds from `input`, or
/// `None` once it exceeds `budget`.
fn serialization_cost(input: &str, budget: u64) -> Option<u64> {
    let mut parser = parse_fragment(
        CostSink::new(),
        ParseOpts::default(),
        QualName::new(None, ns!(html), local_name!("div")),
        vec![],
        false,
    );
    let mut rest = input;
    while !rest.is_empty() {
        let (chunk, tail) = rest.split_at(rest.floor_char_boundary(CHUNK_LEN));
        parser.process(StrTendril::from_slice(chunk));
        if parser.tokenizer.sink.sink.text_cost.get() > budget {
            return None;
        }
        rest = tail;
    }
    Some(parser.finish()).filter(|&cost| cost <= budget)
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
                        sum.saturating_add(attribute_cost(&attr.value, &mut memo))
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

/// `specials * len`. Reconstructed formatting elements share one value buffer, so long
/// values are scanned once however often they are cloned.
fn attribute_cost(value: &StrTendril, memo: &mut HashMap<(*const u8, usize), u64>) -> u64 {
    let scan = || {
        let specials = value.bytes().filter(|&b| is_special(b)).count() as u64;
        specials.saturating_mul(value.len() as u64)
    };
    if value.len() < MEMO_MIN_LEN {
        return scan();
    }
    *memo
        .entry((value.as_ptr(), value.len()))
        .or_insert_with(scan)
}

#[derive(Clone)]
struct Handle {
    id: usize,
    name: Option<Rc<QualName>>,
}

impl Handle {
    const fn unnamed(id: usize) -> Self {
        Self { id, name: None }
    }
}

/// Name reported for a node that is not an element; the tree builder never asks for one.
static NO_NAME: LazyLock<QualName> = LazyLock::new(|| QualName::new(None, ns!(), local_name!("")));

struct CostSink {
    arena: RefCell<Arena>,
    /// Running cost of serialized text. It only grows, so it can end the parse early.
    text_cost: Cell<u64>,
}

impl CostSink {
    fn new() -> Self {
        let mut arena = Arena(Vec::new());
        arena.add(NodeKind::Document);
        Self {
            arena: RefCell::new(arena),
            text_cost: Cell::new(0),
        }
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
    type Output = u64;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> u64 {
        self.arena.into_inner().cost()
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
    use markup5ever_rcdom::{Handle as DomHandle, NodeData, RcDom};
    use proptest::prelude::*;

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
            prop_assert_eq!(serialization_cost(&input, u64::MAX), Some(dom_cost(&input)));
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
        ] {
            assert_eq!(
                serialization_cost(input, u64::MAX),
                Some(dom_cost(input)),
                "{input}"
            );
        }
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
        assert_eq!(serialization_cost(&input, u64::MAX), Some(dom_cost(&input)));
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
