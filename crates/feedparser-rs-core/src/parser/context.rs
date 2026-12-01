//! Shared parse-context types.
//!
//! Bundles the XML event-loop plumbing (`XmlCtx`) and per-item/per-entry
//! parsing state (`EntryCtx`) that would otherwise be threaded as separate
//! parameters through every RSS/Atom/RSS 1.0 helper function, keeping their
//! signatures under clippy's `too_many_arguments` threshold.

use std::collections::HashMap;

use quick_xml::{
    Reader,
    events::{BytesEnd, BytesText, Event},
};

use super::common::decode_entity;
use crate::ParserLimits;
use crate::types::ParsedFeed;
use crate::util::base_url::BaseUrlContext;

/// Source of XML events: a plain quick-xml reader or an [`XmlReader`].
pub trait XmlEvents {
    /// Reads the next event into `buf`.
    fn next_event<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>>;
}

impl XmlEvents for Reader<&[u8]> {
    fn next_event<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        self.read_event_into(buf)
    }
}

impl XmlEvents for XmlReader<'_> {
    fn next_event<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        self.read_event_into(buf)
    }
}

/// The XML reader of one document plus the defects met while reading it.
///
/// [`Self::read_event_into`] is the only way to read, so an unresolvable entity
/// sets bozo even in skipped content and the element depth stays exact.
///
/// The reader keeps its own stack of open element names and resynchronises on a
/// mismatched end tag: unclosed inner elements are closed with synthesized end
/// events, and an end tag that matches no open element is dropped. A parser therefore
/// always sees properly nested events and a stray tag cannot discard the enclosing item.
pub struct XmlReader<'d> {
    inner: Reader<&'d [u8]>,
    /// Names of the open elements, concatenated.
    names: String,
    /// End offset in `names` of each open element, outermost first; its length is the
    /// number of tracked levels, at most `max_tracked`.
    ends: Vec<usize>,
    max_tracked: usize,
    /// Open elements nested deeper than `max_tracked`; their names are not kept.
    untracked: usize,
    /// Synthesized end events still to emit for a resynchronisation.
    pending_ends: usize,
    /// Bit set of the [`Defect`]s recorded so far.
    defects: u8,
    /// The text limit that cut a field, for the [`Defect::TextTruncated`] reason.
    truncated_at: usize,
    xml_error: Option<String>,
}

/// A defect that makes the feed bozo, in the order its reason is preferred.
#[derive(Clone, Copy)]
enum Defect {
    MismatchedEndTag,
    TextTruncated,
    UnresolvedEntity,
    MissingXhtmlDiv,
    ExcessDepth,
}

impl Defect {
    const BY_PRIORITY: [Self; 5] = [
        Self::MismatchedEndTag,
        Self::TextTruncated,
        Self::UnresolvedEntity,
        Self::MissingXhtmlDiv,
        Self::ExcessDepth,
    ];

    const fn bit(self) -> u8 {
        1 << self as u8
    }

    const fn reason(self) -> &'static str {
        match self {
            Self::MismatchedEndTag => "Mismatched or unmatched end tag",
            Self::TextTruncated => "Text field exceeds maximum length",
            Self::UnresolvedEntity => "Unresolvable entity in text",
            Self::MissingXhtmlDiv => "xhtml text construct without a div wrapper",
            Self::ExcessDepth => "XML nesting depth exceeds maximum inside a text element",
        }
    }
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
        Self {
            inner,
            names: String::new(),
            ends: Vec::new(),
            max_tracked: limits.max_nesting_depth,
            untracked: 0,
            pending_ends: 0,
            defects: 0,
            truncated_at: 0,
            xml_error: None,
        }
    }

    /// Reads the next event, recording an entity reference that cannot be resolved.
    ///
    /// The events are properly nested: see the type documentation.
    pub fn read_event_into<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        if self.pending_ends > 0 {
            self.pending_ends -= 1;
            return Ok(Event::End(self.synthesized_end()));
        }
        let event = self.inner.read_event_into(buf)?;
        match &event {
            Event::Start(start) => self.open(start.name().as_ref()),
            Event::End(end) => match self.close(end.name().as_ref()) {
                EndAction::Pass => {}
                EndAction::Resync(unclosed) => {
                    self.record(Defect::MismatchedEndTag);
                    self.pending_ends = self.untracked + unclosed;
                    return Ok(Event::End(self.synthesized_end()));
                }
                // An empty text event stands in for the dropped tag.
                EndAction::Drop => {
                    self.record(Defect::MismatchedEndTag);
                    return Ok(Event::Text(BytesText::new("")));
                }
            },
            Event::GeneralRef(reference) if decode_entity(reference).is_none() => {
                self.record(Defect::UnresolvedEntity);
            }
            _ => {}
        }
        Ok(event)
    }

    fn open(&mut self, name: &str) {
        if self.ends.len() < self.max_tracked {
            self.names.push_str(name);
            self.ends.push(self.names.len());
        } else {
            self.untracked += 1;
        }
    }

    /// Decides what to do with an end tag named `name` and updates the stack.
    ///
    /// Elements nested beyond the cap have no recorded name, so an end tag that names a
    /// tracked element other than the innermost one is taken to close everything inside
    /// it; any other end tag closes one untracked element.
    fn close(&mut self, name: &str) -> EndAction {
        let matched = (0..self.ends.len()).find(|&from_top| self.name_from_top(from_top) == name);
        match matched {
            Some(unclosed) if unclosed > 0 => EndAction::Resync(unclosed),
            _ if self.untracked > 0 => {
                self.untracked -= 1;
                EndAction::Pass
            }
            Some(_) => {
                self.pop_name();
                EndAction::Pass
            }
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
        self.names.truncate(start);
    }

    /// An end event for the innermost open element.
    ///
    /// An untracked element has no name; its end event carries an empty one.
    fn synthesized_end(&mut self) -> BytesEnd<'static> {
        if self.untracked > 0 {
            self.untracked -= 1;
            return BytesEnd::new("");
        }
        let name = self.name_from_top(0).to_owned();
        self.pop_name();
        BytesEnd::new(name)
    }

    /// Records an XML error that the caller recovers from instead of returning.
    pub fn record_xml_error(&mut self, error: &quick_xml::Error) {
        self.xml_error
            .get_or_insert_with(|| format!("XML parsing error: {error}"));
    }

    /// Number of elements currently open.
    pub const fn depth(&self) -> usize {
        self.ends.len() + self.untracked
    }

    /// Records markup inside a text element that exceeds the nesting limit.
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
    /// The tag closes an element this many levels down; the levels above are unclosed.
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
/// Built at the top of `parse_item`/`parse_entry` — never by the caller,
/// since the caller holds `feed: &mut ParsedFeed` and this context borrows
/// `&feed.namespaces` for its lifetime. Carries the read-only context
/// (namespaces, xml:base, xml:lang) plus accumulators written while walking
/// an item/entry's children.
pub struct EntryCtx<'r, 'd, 'p> {
    /// XML event-loop plumbing (reader, buffer, limits).
    pub xml: XmlCtx<'r, 'd>,
    /// The xml:base resolution context inherited from the enclosing feed/channel.
    pub base: &'p BaseUrlContext,
    /// The effective xml:lang for this item/entry, if any.
    pub lang: Option<&'p str>,
    /// Declared namespace prefix -> URI mapping for the whole feed.
    pub namespaces: &'p HashMap<String, String>,
    /// Bozo accumulator (entity-resolution errors, GML coordinate/dims
    /// mismatches, ...), returned to the caller once the item/entry has been
    /// fully parsed.
    pub bozo: bool,
    /// Specific description for `bozo`, set only by the `GeoRSS` GML
    /// `srsDimension`-mismatch case (currently the sole writer); the flush
    /// site falls back to a generic "unresolvable entity" description when
    /// this is `None`. Not a general first-set-wins arbiter across every
    /// bozo cause in the item/entry — an unrelated entity-resolution error
    /// elsewhere in the same item/entry does not compete with this field for
    /// which description wins; the GML message always takes precedence over
    /// the generic fallback when both occurred, regardless of document order.
    pub bozo_reason: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads every event of `xml` and renders start tags as `<n>`, end tags as `</n>`.
    fn trace<'d>(xml: &'d [u8], limits: &ParserLimits) -> (String, XmlReader<'d>) {
        let mut reader = XmlReader::with_limits(xml, limits);
        let mut buf = Vec::new();
        let mut tags = Vec::new();
        loop {
            buf.clear();
            match reader.read_event_into(&mut buf).unwrap() {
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
        assert_eq!(out, "<a><b><c><c></></></b></a>");
        assert!(reader.has_mismatched_end_tag());
        assert_eq!(reader.depth(), 0);
    }

    #[test]
    fn the_cap_is_exclusive_of_one_more_level() {
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        // Both levels are tracked at the cap, so the names are recovered.
        let (at_cap, _) = trace(b"<a><b></a>", &limits);
        assert_eq!(at_cap, "<a><b></b></a>");
        // The third level is untracked: its end is synthesized without a name.
        let (beyond, _) = trace(b"<a><b><c></a>", &limits);
        assert_eq!(beyond, "<a><b><c></></b></a>");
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
            let event = reader.read_event_into(&mut buf).unwrap();
            if matches!(event, Event::Eof) {
                break;
            }
            depths.push(reader.depth());
        }
        assert_eq!(depths, [1, 2, 3, 4, 3, 2, 1, 0]);
    }
}
