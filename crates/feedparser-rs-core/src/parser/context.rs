//! Shared parse-context types.
//!
//! Bundles the XML event-loop plumbing (`XmlCtx`) and per-item/per-entry
//! parsing state (`EntryCtx`) that would otherwise be threaded as separate
//! parameters through every RSS/Atom/RSS 1.0 helper function, keeping their
//! signatures under clippy's `too_many_arguments` threshold.

use std::collections::HashMap;

use quick_xml::{Reader, errors::IllFormedError, events::Event};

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
pub struct XmlReader<'d> {
    inner: Reader<&'d [u8]>,
    depth: usize,
    unresolved_entity: bool,
    missing_xhtml_div: bool,
    excess_depth: bool,
    xml_error: Option<String>,
}

impl<'d> XmlReader<'d> {
    /// Creates a reader over `data`.
    pub fn new(data: &'d [u8]) -> Self {
        Self {
            inner: Reader::from_reader(data),
            depth: 0,
            unresolved_entity: false,
            missing_xhtml_div: false,
            excess_depth: false,
            xml_error: None,
        }
    }

    /// Reads the next event, recording an entity reference that cannot be resolved.
    pub fn read_event_into<'b>(&mut self, buf: &'b mut Vec<u8>) -> quick_xml::Result<Event<'b>> {
        // quick-xml closes the open element before reporting a mismatched end tag.
        let event = self.inner.read_event_into(buf).inspect_err(|error| {
            if matches!(
                error,
                quick_xml::Error::IllFormed(IllFormedError::MismatchedEndTag { .. })
            ) {
                self.depth = self.depth.saturating_sub(1);
            }
        })?;
        match &event {
            Event::Start(_) => self.depth += 1,
            Event::End(_) => self.depth = self.depth.saturating_sub(1),
            Event::GeneralRef(reference) if decode_entity(reference).is_none() => {
                self.unresolved_entity = true;
            }
            _ => {}
        }
        Ok(event)
    }

    /// Records an XML error that the caller recovers from instead of returning.
    pub fn record_xml_error(&mut self, error: &quick_xml::Error) {
        self.xml_error
            .get_or_insert_with(|| format!("XML parsing error: {error}"));
    }

    /// Number of elements currently open.
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// Records markup inside a text element that exceeds the nesting limit.
    pub const fn record_excess_depth(&mut self) {
        self.excess_depth = true;
    }

    /// Records an xhtml text construct that lacks its `<div>` wrapper.
    pub const fn record_missing_xhtml_div(&mut self) {
        self.missing_xhtml_div = true;
    }

    /// Whether an xhtml text construct without a wrapper was recorded.
    #[cfg(test)]
    pub const fn missing_xhtml_div(&self) -> bool {
        self.missing_xhtml_div
    }

    /// Marks `feed` as bozo if any defect was recorded.
    ///
    /// An earlier, more specific `bozo_exception` is kept.
    pub fn report_defects(&self, feed: &mut ParsedFeed) {
        let reason = if let Some(error) = &self.xml_error {
            error.as_str()
        } else if self.unresolved_entity {
            "Unresolvable entity in text"
        } else if self.missing_xhtml_div {
            "xhtml text construct without a div wrapper"
        } else if self.excess_depth {
            "XML nesting depth exceeds maximum inside a text element"
        } else {
            return;
        };
        feed.bozo = true;
        feed.bozo_exception
            .get_or_insert_with(|| reason.to_string());
    }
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
