//! Shared parse-context types.
//!
//! Bundles the XML event-loop plumbing (`XmlCtx`) and per-item/per-entry
//! parsing state (`EntryCtx`) that would otherwise be threaded as separate
//! parameters through every RSS/Atom/RSS 1.0 helper function, keeping their
//! signatures under clippy's `too_many_arguments` threshold.

use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
};

use quick_xml::Reader;

use crate::ParserLimits;
use crate::types::ParsedFeed;
use crate::util::base_url::BaseUrlContext;

/// The XML reader of one document plus what text reads learned about it.
///
/// Text helpers record unresolvable entities here, so a caller that only wants
/// the text cannot lose the bozo signal. Dereferences to the quick-xml reader.
pub struct XmlReader<'d> {
    inner: Reader<&'d [u8]>,
    unresolved_entity: bool,
}

impl<'d> XmlReader<'d> {
    /// Creates a reader over `data`.
    pub fn new(data: &'d [u8]) -> Self {
        Self {
            inner: Reader::from_reader(data),
            unresolved_entity: false,
        }
    }

    /// Records that a text read met an entity it could not resolve.
    pub const fn record_unresolved_entity(&mut self) {
        self.unresolved_entity = true;
    }

    /// Marks `feed` as bozo if any text read recorded an unresolvable entity.
    ///
    /// An earlier, more specific `bozo_exception` is kept.
    pub fn report_unresolved_entity(&self, feed: &mut ParsedFeed) {
        if self.unresolved_entity {
            feed.bozo = true;
            feed.bozo_exception
                .get_or_insert_with(|| "Unresolvable entity in text".to_string());
        }
    }
}

impl<'d> Deref for XmlReader<'d> {
    type Target = Reader<&'d [u8]>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for XmlReader<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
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
