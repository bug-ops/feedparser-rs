//! RSS 1.0 (RDF) parser implementation
//!
//! RSS 1.0 differs significantly from RSS 2.0:
//! - Uses RDF (Resource Description Framework) as the container
//! - Root element is `<rdf:RDF>` instead of `<rss>`
//! - Items are siblings of channel, not children
//! - Items have `rdf:about` attributes for identification
//! - Supports Dublin Core and other RDF vocabularies

use std::collections::HashMap;

use crate::{
    ParserLimits,
    error::{FeedError, Result},
    namespace::{dublin_core, georss, namespaces as ns_uris, syndication, threading},
    types::{Entry, FeedVersion, Image, ParsedFeed, TextConstruct, TextType},
    util::base_url::BaseUrlContext,
};
use quick_xml::events::{BytesStart, Event};

use super::common::{
    EVENT_BUFFER_CAPACITY, LimitedCollectionExt, admit_or_skip_entry, check_depth,
    collect_attributes, entry_capacity_hint, extract_namespaces, extract_xml_base,
    extract_xml_lang, init_feed, is_dc_tag, is_geo_coordinate, is_geo_tag, is_georss_tag,
    is_media_tag, is_syn_tag, is_thr_tag, keeps_earlier_value, open_tag, parse_georss_where,
    read_child_event, read_dc_text, read_prose, read_prose_str, read_text, read_text_str,
    skip_element, skip_to_end_qualified,
};
use super::context::{EntryCtx, ItemName, ItemScope, XmlCtx, XmlReader, parse_with_implied_ends};
use super::media::parse_feed_media;
use super::rss::{handle_channel_podcast, handle_item_podcast, parse_item_ns_text};

/// Per-RDF-root parse context: XML plumbing plus the mutable xml:base/xml:lang
/// state that `handle_rdf_root` populates from the `<rdf:RDF>` root element.
struct RdfCtx<'r, 'd> {
    /// XML event-loop plumbing (reader, buffer, limits).
    xml: XmlCtx<'r, 'd>,
    /// xml:base resolution context, updated from the RDF root element.
    base: BaseUrlContext,
    /// xml:lang inherited by items that don't declare their own.
    lang: Option<String>,
}

/// Parse RSS 1.0 (RDF) feed from raw bytes
///
/// Parses an RSS 1.0 feed in tolerant mode, setting the bozo flag
/// on errors but continuing to extract as much data as possible.
///
/// # Arguments
///
/// * `data` - Raw RSS 1.0 XML data
///
/// # Returns
///
/// * `Ok(ParsedFeed)` - Successfully parsed feed (may have bozo flag set)
/// * `Err(FeedError)` - Fatal error that prevented any parsing
///
/// # Examples
///
/// ```ignore
/// let xml = br#"
///     <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
///              xmlns="http://purl.org/rss/1.0/">
///         <channel rdf:about="http://example.com/">
///             <title>Example</title>
///             <link>http://example.com/</link>
///             <description>Example RSS 1.0 feed</description>
///         </channel>
///         <item rdf:about="http://example.com/item1">
///             <title>First Item</title>
///             <link>http://example.com/item1</link>
///         </item>
///     </rdf:RDF>
/// "#;
///
/// let feed = parse_rss10(xml).unwrap();
/// assert_eq!(feed.feed.title.as_deref(), Some("Example"));
/// ```
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "format-specific entry point kept beside the options-based one used by dispatch"
    )
)]
pub fn parse_rss10(data: &[u8]) -> Result<ParsedFeed> {
    parse_rss10_with_limits(data, ParserLimits::default())
}

/// Parse RSS 1.0 with custom parser limits
///
/// Relative URI resolution is always enabled; use [`parse_rss10_with_options`] to
/// control it.
pub fn parse_rss10_with_limits(data: &[u8], limits: ParserLimits) -> Result<ParsedFeed> {
    parse_rss10_with_options(data, limits, true)
}

/// Parse RSS 1.0 with custom parser limits and relative URI resolution control
pub fn parse_rss10_with_options(
    data: &[u8],
    limits: ParserLimits,
    resolve_relative_uris: bool,
) -> Result<ParsedFeed> {
    limits
        .check_feed_size(data.len())
        .map_err(|e| FeedError::InvalidFormat(e.to_string()))?;

    let scope = ItemScope {
        item: "item",
        naming: ItemName::Local,
        container: "RDF",
        barrier: Some("channel"),
    };
    Ok(parse_with_implied_ends(scope, |implied| {
        parse_rss10_pass(data, &limits, resolve_relative_uris, implied)
    }))
}

/// One parsing pass; also reports whether the reader had to resynchronise.
fn parse_rss10_pass(
    data: &[u8],
    limits: &ParserLimits,
    resolve_relative_uris: bool,
    implied: Option<ItemScope>,
) -> (ParsedFeed, bool) {
    let mut reader = XmlReader::with_limits(data, limits).with_implied_ends(implied);

    let mut feed = init_feed(FeedVersion::Rss10);
    feed.entries
        .reserve(entry_capacity_hint(data.len(), limits));
    let mut buf = Vec::with_capacity(EVENT_BUFFER_CAPACITY);
    let mut depth: usize = 1;
    let mut ctx = RdfCtx {
        xml: XmlCtx {
            reader: &mut reader,
            buf: &mut buf,
            limits,
        },
        base: BaseUrlContext::new().with_resolve(resolve_relative_uris),
        lang: None,
    };

    loop {
        match ctx.xml.reader.read_event_into(ctx.xml.buf) {
            Ok(ref event) if let Some((e, form)) = open_tag(event) => {
                let is_empty = form.is_empty();
                // NOTE: Allocation here is necessary due to borrow checker constraints.
                // We need an owned element to pass &mut buf to helper functions simultaneously.
                let element = e.to_owned();

                depth += 1;

                dispatch_rdf_element(&mut ctx, &element, is_empty, &mut feed, &mut depth);
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => {
                if depth > 1 {
                    feed.bozo = true;
                    feed.bozo_exception =
                        Some("Feed is truncated or has unclosed XML elements".to_string());
                }
                break;
            }
            Err(e) => {
                feed.bozo = true;
                feed.bozo_exception = Some(format!("XML parsing error: {e}"));
                break;
            }
            _ => {}
        }
        ctx.xml.buf.clear();
    }

    let root_lang = ctx.lang;
    reader.report_defects(&mut feed);
    // Deliberate deviation from Python feedparser, which ignores the root xml:lang here (#612).
    // Applied last so that <dc:language> takes precedence over the root, as in RSS 2.0.
    if feed.feed.language.is_none() {
        feed.feed.language = root_lang.map(Into::into);
    }

    (feed, reader.resynced())
}

/// Dispatch a single RDF root child element (`channel`, `item`, `image`, `textinput`,
/// or the RDF root itself) to its handler.
///
/// Depth accounting: `depth` is already incremented by the caller for this event.
/// `rdf:RDF` nets `+1` with no matching `-1` here (deferred to its `Event::End`);
/// every other branch decrements exactly once here, and its helpers never touch `depth`.
fn dispatch_rdf_element(
    ctx: &mut RdfCtx,
    element: &BytesStart<'_>,
    is_empty: bool,
    feed: &mut ParsedFeed,
    depth: &mut usize,
) {
    let name = element.local_name();
    let full_name = element.name();

    if name.as_ref() == "RDF" || full_name.as_ref() == "rdf:RDF" {
        handle_rdf_root(ctx, element, feed);
    } else if name.as_ref() == "channel" {
        handle_rdf_channel(ctx, element, is_empty, feed, depth);
        *depth = depth.saturating_sub(1);
    } else if name.as_ref() == "item" {
        parse_rdf_item(ctx, element, is_empty, feed, depth);
        *depth = depth.saturating_sub(1);
    } else if name.as_ref() == "image" {
        if !is_empty
            && let Ok(image) = parse_image(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)
        {
            feed.feed.image = Some(image);
        }
        *depth = depth.saturating_sub(1);
    } else if name.as_ref() == "textinput" || name.as_ref() == "textInput" {
        // Skip textinput element (rarely used); self-closing refs need no skip
        if !is_empty {
            skip_or_resync(ctx, element, feed, *depth);
        }
        *depth = depth.saturating_sub(1);
    } else {
        // Skip unknown elements at RDF level; self-closing tags need no skip
        if !is_empty {
            skip_or_resync(ctx, element, feed, *depth);
        }
        *depth = depth.saturating_sub(1);
    }
}

/// Skip the open `element` and its subtree; on failure (nesting overflow or ill-formed
/// XML while skipping) record bozo and drain to the element's closing tag instead of
/// aborting the feed.
///
/// An earlier bozo description is kept (first error wins), as in RSS 2.0 and Atom.
fn skip_or_resync(ctx: &mut RdfCtx, element: &BytesStart<'_>, feed: &mut ParsedFeed, depth: usize) {
    let Err(err) = skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth) else {
        return;
    };
    resync_after_skip_error(ctx, element, feed, &err);
}

/// Record `err` as bozo (first error wins) and drain to `element`'s closing tag.
fn resync_after_skip_error(
    ctx: &mut RdfCtx,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    err: &FeedError,
) {
    if !feed.bozo {
        feed.bozo_exception = Some(err.to_string());
    }
    feed.bozo = true;
    skip_to_end_qualified(
        ctx.xml.reader,
        ctx.xml.buf,
        element.name().as_ref().as_bytes(),
    );
}

/// Handle the `<rdf:RDF>` root element: namespaces, xml:lang, xml:base.
///
/// Does not decrement `depth` — the root element's matching decrement happens
/// later at its `Event::End`.
fn handle_rdf_root(ctx: &mut RdfCtx, element: &BytesStart<'_>, feed: &mut ParsedFeed) {
    extract_namespaces(element, feed, ctx.xml.limits);
    // Extract xml:lang and xml:base from <rdf:RDF> root
    ctx.lang =
        extract_xml_lang(element, ctx.xml.limits.max_attribute_length).filter(|s| !s.is_empty());
    if let Some(xml_base) = extract_xml_base(element, ctx.xml.limits.max_attribute_length) {
        ctx.base.update_base(&xml_base);
    }
}

/// Handle the `<channel>` element: extract `rdf:about` as feed ID, then parse.
///
/// Converts a `parse_channel` error into a feed-level bozo internally — this is
/// the only RDF-root branch that does so; all others propagate via `?`.
fn handle_rdf_channel(
    ctx: &mut RdfCtx,
    element: &BytesStart<'_>,
    is_empty: bool,
    feed: &mut ParsedFeed,
    depth: &mut usize,
) {
    for attr in element.attributes().flatten() {
        if (attr.key.as_ref() == "rdf:about" || attr.key.local_name().as_ref() == "about")
            && let Ok(value) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        {
            feed.feed.id = Some(value.as_ref().into());
        }
    }
    if !is_empty && let Err(e) = parse_channel(ctx.xml.reader, feed, ctx.xml.limits, depth) {
        feed.bozo = true;
        feed.bozo_exception = Some(e.to_string());
    }
}

/// Parse a top-level `<item>` element (RSS 1.0 items are siblings of `<channel>`).
///
/// Leaves `depth` as it found it on every exit path; [`dispatch_rdf_element`] owns the
/// single decrement.
fn parse_rdf_item(
    ctx: &mut RdfCtx,
    element: &BytesStart<'_>,
    is_empty: bool,
    feed: &mut ParsedFeed,
    depth: &mut usize,
) {
    // A self-closing <item/> has no content to skip or read.
    if *depth > ctx.xml.limits.max_nesting_depth {
        feed.bozo = true;
        feed.bozo_exception = Some(format!(
            "XML nesting depth {} exceeds maximum {}",
            depth, ctx.xml.limits.max_nesting_depth
        ));
        if !is_empty {
            skip_or_resync(ctx, element, feed, *depth);
        }
        return;
    }

    // Extract rdf:about as item ID first (before releasing borrow on buf)
    let item_id = element.attributes().flatten().find_map(|attr| {
        if attr.key.as_ref() == "rdf:about" || attr.key.local_name().as_ref() == "about" {
            attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.to_string())
        } else {
            None
        }
    });

    // Extract item-level xml:lang (falls back to rdf_lang) and xml:base
    let item_lang_owned = extract_xml_lang(element, ctx.xml.limits.max_attribute_length);
    // An explicit empty xml:lang clears the inherited language.
    let effective_item_lang = item_lang_owned
        .as_deref()
        .or(ctx.lang.as_deref())
        .filter(|s| !s.is_empty());
    let item_base_owned = extract_xml_base(element, ctx.xml.limits.max_attribute_length);
    let item_base_ctx = item_base_owned
        .as_deref()
        .map_or_else(|| ctx.base.child(), |b| ctx.base.child_with_base(b));

    let admitted = if is_empty {
        Ok(feed.admits_entry(ctx.xml.limits))
    } else {
        admit_or_skip_entry(feed, ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, *depth)
    };
    match admitted {
        Ok(true) => {}
        Ok(false) => return,
        Err(err) => {
            resync_after_skip_error(ctx, element, feed, &err);
            return;
        }
    }

    match parse_item(
        &mut ctx.xml,
        depth,
        item_id,
        effective_item_lang,
        &item_base_ctx,
        &feed.namespaces,
        is_empty,
    ) {
        Ok((entry, item_bozo, bozo_reason)) => {
            if item_bozo && !feed.bozo {
                feed.bozo = true;
                feed.bozo_exception = Some(
                    bozo_reason
                        .unwrap_or("Unresolvable entity in entry field")
                        .to_string(),
                );
            }
            feed.entries.push(entry);
        }
        Err(err) => {
            feed.bozo = true;
            feed.bozo_exception = Some(err.to_string());
        }
    }
}

/// Parse <channel> element (feed metadata)
fn parse_channel(
    reader: &mut XmlReader<'_>,
    feed: &mut ParsedFeed,
    limits: &ParserLimits,
    depth: &mut usize,
) -> Result<()> {
    let mut buf = Vec::with_capacity(EVENT_BUFFER_CAPACITY);

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(ref event) if let Some((e, form)) = open_tag(event) => {
                let is_empty = form.is_empty();

                *depth += 1;
                check_depth(*depth, limits.max_nesting_depth)?;

                let qname = e.name();
                let standard = standard_local_name(qname.as_ref(), &feed.namespaces);

                match standard {
                    Some(tag) if !is_empty && let Some(element) = ChannelText::from_name(tag) => {
                        let mut xml = XmlCtx {
                            reader: &mut *reader,
                            buf: &mut buf,
                            limits,
                        };
                        parse_channel_standard(&mut xml, element, feed)?;
                    }
                    Some("items") => {
                        // RSS 1.0 has an <items> element containing rdf:Seq with rdf:li references
                        // We skip this as items are parsed at the RDF root level
                        if !is_empty {
                            skip_element(reader, &mut buf, limits, *depth)?;
                        }
                    }
                    Some("image" | "textinput" | "textInput") => {
                        // Self-closing refs (e.g. <image rdf:resource="..."/>) need no skip
                        if !is_empty {
                            skip_element(reader, &mut buf, limits, *depth)?;
                        }
                    }
                    _ => {
                        let element = e.to_owned();
                        let mut xml = XmlCtx {
                            reader: &mut *reader,
                            buf: &mut buf,
                            limits,
                        };
                        parse_rss10_channel_extension(&mut xml, &element, feed, *depth, is_empty)?;
                    }
                }
                *depth = depth.saturating_sub(1);
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == "channel" => {
                break;
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(FeedError::xml(e)),
            _ => {}
        }
        buf.clear();
    }

    Ok(())
}

/// The local name of an element that belongs to the RSS 1.0 namespace.
///
/// Matches the qualified name: an unprefixed element, or one whose prefix is bound to the
/// RSS 1.0 namespace. `dc:title` and `media:title` are other namespaces' elements.
fn standard_local_name<'a>(
    qname: &'a str,
    namespaces: &HashMap<String, String>,
) -> Option<&'a str> {
    match qname.split_once(':') {
        None => Some(qname),
        Some((prefix, local))
            if namespaces
                .get(prefix)
                .is_some_and(|uri| uri == ns_uris::RSS_10) =>
        {
            Some(local)
        }
        Some(_) => None,
    }
}

/// A standard text element of an RSS 1.0 channel.
#[derive(Clone, Copy)]
enum ChannelText {
    Title,
    Link,
    Description,
}

impl ChannelText {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "title" => Some(Self::Title),
            "link" => Some(Self::Link),
            "description" => Some(Self::Description),
            _ => None,
        }
    }
}

/// Parse a standard RSS 1.0 channel element.
///
/// An empty element leaves an earlier value in place.
fn parse_channel_standard(
    ctx: &mut XmlCtx,
    element: ChannelText,
    feed: &mut ParsedFeed,
) -> Result<()> {
    // RSS 1.0 has no per-element type attribute; text is treated as potentially
    // unsafe HTML by default (fail-closed, #438).
    let html = |value| TextConstruct {
        value,
        content_type: TextType::Html,
        language: None,
        base: None,
    };
    match element {
        ChannelText::Title => {
            let text = read_prose_str(ctx.reader, ctx.buf, ctx.limits)?;
            if !keeps_earlier_value(&text, feed.feed.title.as_deref()) {
                feed.feed.set_title(html(text));
            }
        }
        ChannelText::Link => {
            let text = read_text_str(ctx.reader, ctx.buf, ctx.limits)?;
            if !text.is_empty() {
                feed.feed
                    .set_alternate_link(text, ctx.limits.max_links_per_feed);
            }
        }
        ChannelText::Description => {
            let text = read_prose_str(ctx.reader, ctx.buf, ctx.limits)?;
            if !keeps_earlier_value(&text, feed.feed.subtitle.as_deref()) {
                feed.feed.set_subtitle(html(text));
            }
        }
    }
    Ok(())
}

/// Parse extension tags at RSS 1.0 channel level: Podcast 2.0 first (self-closing
/// elements included), then the text-carrying namespaces.
fn parse_rss10_channel_extension(
    xml: &mut XmlCtx,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: usize,
    is_empty: bool,
) -> Result<()> {
    if handle_channel_podcast(xml, element, feed, depth, is_empty)? {
        return Ok(());
    }
    let qname = element.name();
    if let Some(media_element) = is_media_tag(qname.as_ref().as_bytes(), &feed.namespaces) {
        let (attrs, _) = collect_attributes(element);
        return parse_feed_media(xml, media_element, &attrs, &mut feed.feed, depth, is_empty);
    }
    if is_empty {
        return Ok(());
    }
    parse_rss10_channel_namespace(xml, element.name().as_ref().as_bytes(), feed, depth)
}

/// Parse Dublin Core, Syndication, `GeoRSS`, and W3C Geo namespace tags at RSS 1.0
/// channel level. Falls back to `skip_element` for unrecognized tags.
///
/// Not part of the item-tier `EntryCtx` batch — called from [`parse_channel`],
/// which owns a separate local `buf` and has no base/lang.
fn parse_rss10_channel_namespace(
    ctx: &mut XmlCtx,
    full_name: &[u8],
    feed: &mut ParsedFeed,
    depth: usize,
) -> Result<()> {
    if let Some(dc_element) = is_dc_tag(full_name, &feed.namespaces) {
        let dc_elem = dc_element.to_string();
        let (text, _) = read_dc_text(ctx.reader, ctx.buf, ctx.limits, &dc_elem)?;
        dublin_core::handle_feed_element(&dc_elem, &text, &mut feed.feed, ctx.limits);
    } else if let Some(syn_element) = is_syn_tag(full_name) {
        let syn_elem = syn_element.to_string();
        let text = read_text_str(ctx.reader, ctx.buf, ctx.limits)?;
        syndication::handle_feed_element(&syn_elem, &text, &mut feed.feed);
    } else if let Some(georss_element) = is_georss_tag(full_name) {
        if georss_element == "where" {
            let (loc, had_bozo, bozo_reason) =
                parse_georss_where(ctx.reader, ctx.buf, ctx.limits, depth)?;
            if had_bozo && !feed.bozo {
                feed.bozo = true;
                feed.bozo_exception = Some(
                    bozo_reason
                        .unwrap_or("Unresolvable entity in feed field")
                        .to_string(),
                );
            }
            if let Some(loc) = loc {
                georss::merge_geometry(&mut feed.feed.r#where, loc);
            }
        } else {
            let georss_elem = georss_element.to_string();
            let text = read_text_str(ctx.reader, ctx.buf, ctx.limits)?;
            georss::handle_feed_element(georss_elem.as_bytes(), &text, &mut feed.feed, ctx.limits);
        }
    } else if let Some(geo_element) = is_geo_tag(full_name) {
        if is_geo_coordinate(geo_element) {
            let geo_elem = geo_element.to_string();
            let text = read_text_str(ctx.reader, ctx.buf, ctx.limits)?;
            georss::handle_feed_geo_element(geo_elem.as_bytes(), &text, &mut feed.feed);
        }
    } else {
        skip_element(ctx.reader, ctx.buf, ctx.limits, depth)?;
    }
    Ok(())
}

/// Parse <item> element (entry)
///
/// Returns `(entry, bozo, bozo_reason)`, where `bozo` reflects any
/// unresolved entity reference or GML coordinate/dims mismatch encountered
/// while reading this item's text fields, and `bozo_reason` is a specific
/// description when available.
fn parse_item(
    xml: &mut XmlCtx,
    depth: &mut usize,
    item_id: Option<String>,
    lang: Option<&str>,
    base_ctx: &BaseUrlContext,
    namespaces: &HashMap<String, String>,
    is_empty: bool,
) -> Result<(Entry, bool, Option<&'static str>)> {
    let mut entry = Entry::with_capacity();
    entry.id = item_id.map(std::convert::Into::into);

    let mut ctx = EntryCtx {
        xml: xml.reborrow(),
        base: base_ctx,
        lang,
        namespaces,
        bozo: false,
        bozo_reason: None,
    };

    loop {
        match read_child_event(ctx.xml.reader, ctx.xml.buf, is_empty) {
            Ok(ref event) if let Some((e, form)) = open_tag(event) => {
                let is_empty = form.is_empty();
                // NOTE: Allocation here is necessary due to borrow checker constraints.
                // We need an owned element to pass &mut buf to helper functions simultaneously.
                let element = e.to_owned();

                *depth += 1;
                check_depth(*depth, ctx.xml.limits.max_nesting_depth)?;

                let name = element.local_name();
                let full_name = element.name();

                // NOTE: the tag list below must stay in sync with the inner `match` in
                // parse_rss10_item_standard — a tag routed there that the handler
                // doesn't also match falls through its silent `_ => {}` and consumes
                // no events, desyncing the event stream.
                match name.as_ref().as_bytes() {
                    b"title" | b"link" | b"description" if !is_empty => {
                        parse_rss10_item_standard(&mut ctx, name.as_ref().as_bytes(), &mut entry)?;
                    }
                    _ => {
                        parse_rss10_item_namespace(
                            &mut ctx,
                            &element,
                            full_name.as_ref().as_bytes(),
                            &mut entry,
                            *depth,
                            is_empty,
                        )?;
                    }
                }
                *depth = depth.saturating_sub(1);
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == "item" => {
                break;
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(FeedError::xml(e)),
            _ => {}
        }
        ctx.xml.buf.clear();
    }

    // dc:creator takes precedence over <author>
    if let Some(dc) = &entry.dc_creator {
        entry.author = Some(dc.clone());
    }

    Ok((entry, ctx.bozo, ctx.bozo_reason))
}

/// Parse standard RSS 1.0 item elements: title, link, description.
fn parse_rss10_item_standard(ctx: &mut EntryCtx, name: &[u8], entry: &mut Entry) -> Result<()> {
    // keep tag list in sync with the dispatcher arm in parse_item
    match name {
        b"title" => {
            let (text, had_bozo) = read_prose(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
            ctx.bozo |= had_bozo;
            if keeps_earlier_value(&text, entry.title.as_deref()) {
                return Ok(());
            }
            entry.title = Some(text.clone());
            // See feed-level <title> above: no type attribute, so treated
            // as potentially unsafe HTML by default (fail-closed, #438).
            entry.title_detail = Some(TextConstruct {
                value: text,
                content_type: TextType::Html,
                language: ctx.lang.filter(|s| !s.is_empty()).map(Into::into),
                base: ctx.base.base().map(ToString::to_string),
            });
        }
        b"link" => {
            let link_text = read_text_str(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
            if !link_text.is_empty() {
                entry.set_alternate_link(link_text, ctx.xml.limits.max_links_per_entry);
            }
        }
        b"description" => {
            let (desc, had_bozo) = read_prose(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
            ctx.bozo |= had_bozo;
            if keeps_earlier_value(&desc, entry.summary.as_deref()) {
                return Ok(());
            }
            entry.summary = Some(desc.clone());
            entry.summary_detail = Some(TextConstruct {
                value: desc,
                content_type: TextType::Html,
                language: ctx.lang.filter(|s| !s.is_empty()).map(Into::into),
                base: ctx.base.base().map(ToString::to_string),
            });
        }
        _ => {}
    }
    Ok(())
}

/// Parse namespaced RSS 1.0 item elements (Dublin Core, Content, `GeoRSS`, Geo,
/// Threading), plus the self-closing `thr:in-reply-to` special case.
fn parse_rss10_item_namespace(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    full_name: &[u8],
    entry: &mut Entry,
    depth: usize,
    is_empty: bool,
) -> Result<()> {
    if handle_item_podcast(ctx, element, entry, depth, is_empty)? {
        return Ok(());
    }
    if is_empty
        && let Some(thr_element) = is_thr_tag(full_name)
        && thr_element == "in-reply-to"
    {
        // thr:in-reply-to may be self-closing and carry attributes
        if let Some(reply) = threading::parse_in_reply_to_from_attrs(
            element.attributes().flatten(),
            ctx.xml.limits.max_attribute_length,
        ) {
            entry
                .in_reply_to
                .try_push_limited(reply, ctx.xml.limits.max_links_per_entry);
        }
        return Ok(());
    } else if is_empty {
        // other self-closing elements: no content to process
        return Ok(());
    }

    if parse_item_ns_text(ctx, full_name, entry, false)? {
        return Ok(());
    }
    if parse_rss10_item_ns_geo_thr(ctx, element, full_name, entry, depth)? {
        return Ok(());
    }
    skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)
}

/// Parse `GeoRSS`, W3C Geo, and Threading namespace tags at RSS 1.0 item level.
///
/// Returns `Ok(true)` if the tag was recognized and handled, `Ok(false)` if not recognized.
fn parse_rss10_item_ns_geo_thr(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    full_name: &[u8],
    entry: &mut Entry,
    depth: usize,
) -> Result<bool> {
    if let Some(georss_element) = is_georss_tag(full_name) {
        if georss_element == "where" {
            let (loc, had_bozo, bozo_reason) =
                parse_georss_where(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
            ctx.bozo |= had_bozo;
            if let Some(reason) = bozo_reason {
                ctx.bozo_reason.get_or_insert(reason);
            }
            if let Some(loc) = loc {
                georss::merge_geometry(&mut entry.r#where, loc);
            }
        } else {
            let georss_elem = georss_element.to_string();
            let (text, had_bozo) = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
            ctx.bozo |= had_bozo;
            georss::handle_entry_element(georss_elem.as_bytes(), &text, entry, ctx.xml.limits);
        }
        Ok(true)
    } else if let Some(geo_element) = is_geo_tag(full_name) {
        if is_geo_coordinate(geo_element) {
            let geo_elem = geo_element.to_string();
            let (text, had_bozo) = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
            ctx.bozo |= had_bozo;
            georss::handle_entry_geo_element(geo_elem.as_bytes(), &text, entry);
        }
        Ok(true)
    } else if let Some(thr_element) = is_thr_tag(full_name) {
        // Atom Threading Extensions (RFC 4685)
        match thr_element {
            "in-reply-to" => {
                if let Some(reply) = threading::parse_in_reply_to_from_attrs(
                    element.attributes().flatten(),
                    ctx.xml.limits.max_attribute_length,
                ) {
                    // Shares max_links_per_entry limit; split if needed later
                    entry
                        .in_reply_to
                        .try_push_limited(reply, ctx.xml.limits.max_links_per_entry);
                }
                skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
            }
            "total" => {
                let (text, had_bozo) = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)?;
                ctx.bozo |= had_bozo;
                threading::handle_total(&text, entry);
            }
            _ => {
                skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
            }
        }
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Parse <image> element
fn parse_image(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: &mut usize,
) -> Result<Image> {
    let mut url = String::new();
    let mut title = None;
    let mut link = None;

    loop {
        match reader.read_event_into(buf) {
            Ok(ref event) if let Some((e, form)) = open_tag(event) => {
                let is_empty = form.is_empty();

                *depth += 1;
                check_depth(*depth, limits.max_nesting_depth)?;

                if !is_empty {
                    match e.local_name().as_ref() {
                        "url" => url = read_text_str(reader, buf, limits)?,
                        "title" => title = Some(read_prose_str(reader, buf, limits)?),
                        "link" => link = Some(read_text_str(reader, buf, limits)?),
                        _ => skip_element(reader, buf, limits, *depth)?,
                    }
                }
                *depth = depth.saturating_sub(1);
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == "image" => break,
            Ok(Event::Eof) => break,
            Err(e) => return Err(FeedError::xml(e)),
            _ => {}
        }
        buf.clear();
    }

    if url.is_empty() {
        return Err(FeedError::InvalidFormat("Image missing url".to_string()));
    }

    Ok(Image {
        url: url.into(),
        title,
        link,
        width: None,
        height: None,
        description: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::Offset;

    #[test]
    fn test_parse_basic_rss10() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/">
            <channel rdf:about="http://example.com/">
                <title>Test Feed</title>
                <link>http://example.com</link>
                <description>Test description</description>
            </channel>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Rss10);
        assert!(!feed.bozo);
        assert_eq!(feed.feed.title.as_deref(), Some("Test Feed"));
        assert_eq!(feed.feed.link.as_deref(), Some("http://example.com"));
        assert_eq!(feed.feed.subtitle.as_deref(), Some("Test description"));
        assert_eq!(feed.feed.id.as_deref(), Some("http://example.com/"));
    }

    #[test]
    fn test_parse_rss10_with_items() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
                <items>
                    <rdf:Seq>
                        <rdf:li resource="http://example.com/1"/>
                        <rdf:li resource="http://example.com/2"/>
                    </rdf:Seq>
                </items>
            </channel>
            <item rdf:about="http://example.com/1">
                <title>Item 1</title>
                <link>http://example.com/1</link>
                <description>Description 1</description>
            </item>
            <item rdf:about="http://example.com/2">
                <title>Item 2</title>
                <link>http://example.com/2</link>
            </item>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.entries.len(), 2);
        assert_eq!(feed.entries[0].title.as_deref(), Some("Item 1"));
        assert_eq!(feed.entries[0].id.as_deref(), Some("http://example.com/1"));
        assert_eq!(feed.entries[1].title.as_deref(), Some("Item 2"));
    }

    #[test]
    fn test_parse_rss10_with_dublin_core() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/"
                 xmlns:dc="http://purl.org/dc/elements/1.1/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
                <dc:creator>John Doe</dc:creator>
                <dc:rights>Copyright 2024</dc:rights>
            </channel>
            <item rdf:about="http://example.com/1">
                <title>Item 1</title>
                <link>http://example.com/1</link>
                <dc:date>2024-12-15T10:00:00Z</dc:date>
                <dc:creator>Jane Smith</dc:creator>
            </item>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.feed.dc_creator.as_deref(), Some("John Doe"));
        assert_eq!(feed.feed.dc_rights.as_deref(), Some("Copyright 2024"));

        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert!(entry.updated.is_some());
        assert!(entry.published.is_some());
        let dt = Offset::UTC.to_datetime(entry.updated.unwrap());
        assert_eq!(dt.year(), 2024);
        assert_eq!(dt.month(), 12);
        assert_eq!(dt.day(), 15);
    }

    #[test]
    fn test_parse_rss10_with_image() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
            </channel>
            <image rdf:about="http://example.com/logo.png">
                <url>http://example.com/logo.png</url>
                <title>Logo</title>
                <link>http://example.com</link>
            </image>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert!(feed.feed.image.is_some());
        let img = feed.feed.image.as_ref().unwrap();
        assert_eq!(img.url, "http://example.com/logo.png");
        assert_eq!(img.title.as_deref(), Some("Logo"));
    }

    #[test]
    fn test_parse_rss10_without_rdf_prefix() {
        // Some RSS 1.0 feeds don't use the rdf: prefix
        let xml = br#"<?xml version="1.0"?>
        <RDF xmlns="http://purl.org/rss/1.0/"
             xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <channel>
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
            </channel>
        </RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Rss10);
        assert_eq!(feed.feed.title.as_deref(), Some("Test"));
    }

    #[test]
    fn test_parse_rss10_entry_limit() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
            </channel>
            <item rdf:about="http://example.com/1"><title>1</title><link>http://example.com/1</link></item>
            <item rdf:about="http://example.com/2"><title>2</title><link>http://example.com/2</link></item>
            <item rdf:about="http://example.com/3"><title>3</title><link>http://example.com/3</link></item>
            <item rdf:about="http://example.com/4"><title>4</title><link>http://example.com/4</link></item>
        </rdf:RDF>"#;

        let limits = ParserLimits {
            max_entries: 2,
            ..Default::default()
        };
        let feed = parse_rss10_with_limits(xml, limits).unwrap();
        assert_eq!(feed.entries.len(), 2);
        assert!(feed.bozo);
    }

    #[test]
    fn test_parse_rss10_malformed_continues() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
            </channel>
            <item rdf:about="http://example.com/1">
                <title>Item 1</title>
                <!-- Missing close tag but continues -->
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        // Should still extract some data
        assert_eq!(feed.feed.title.as_deref(), Some("Test"));
    }

    #[test]
    fn test_is_dc_tag_valid() {
        let ns = HashMap::new();
        assert_eq!(is_dc_tag(b"dc:creator", &ns), Some("creator"));
        assert_eq!(is_dc_tag(b"dc:date", &ns), Some("date"));
        assert_eq!(is_dc_tag(b"dc:description", &ns), Some("description"));
        assert_eq!(is_dc_tag(b"dc:subject", &ns), Some("subject"));
        assert_eq!(is_dc_tag(b"dc:content-type", &ns), Some("content-type"));
    }

    #[test]
    fn test_is_dc_tag_rejects_malicious() {
        let ns = HashMap::new();
        // Path traversal attempts
        assert!(is_dc_tag(b"dc:../../etc/passwd", &ns).is_none());
        assert!(is_dc_tag(b"dc:../../../root", &ns).is_none());

        // Special characters
        assert!(is_dc_tag(b"dc:invalid<tag>", &ns).is_none());
        assert!(is_dc_tag(b"dc:tag&name", &ns).is_none());
        assert!(is_dc_tag(b"dc:tag;name", &ns).is_none());
        assert!(is_dc_tag(b"dc:tag/name", &ns).is_none());
        assert!(is_dc_tag(b"dc:tag\\name", &ns).is_none());

        // Empty tag name
        assert!(is_dc_tag(b"dc:", &ns).is_none());
    }

    #[test]
    fn test_is_dc_tag_non_dc() {
        let ns = HashMap::new();
        assert!(is_dc_tag(b"title", &ns).is_none());
        assert!(is_dc_tag(b"link", &ns).is_none());
        assert!(is_dc_tag(b"atom:title", &ns).is_none());
    }

    #[test]
    fn test_dc_date_maps_to_updated_and_published() {
        let xml = include_bytes!("../../../../tests/fixtures/rss10_dc_date.xml");
        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert!(
            entry.updated.is_some(),
            "entry.updated should be set from dc:date"
        );
        assert!(
            entry.published.is_some(),
            "entry.published should be set from dc:date as fallback"
        );
        let dt = Offset::UTC.to_datetime(entry.updated.unwrap());
        assert_eq!(dt.year(), 2025);
        assert_eq!(dt.month(), 1);
        assert_eq!(dt.day(), 15);
        assert_eq!(entry.updated_str.as_deref(), Some("2025-01-15T10:00:00Z"));
    }

    #[test]
    fn test_parse_rss10_with_content_encoded() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/"
                 xmlns:content="http://purl.org/rss/1.0/modules/content/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
            </channel>
            <item rdf:about="http://example.com/1">
                <title>Item 1</title>
                <link>http://example.com/1</link>
                <description>Brief summary</description>
                <content:encoded><![CDATA[<p>Full <strong>HTML</strong> content</p>]]></content:encoded>
            </item>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert_eq!(feed.entries.len(), 1);

        let entry = &feed.entries[0];
        assert_eq!(entry.summary.as_deref(), Some("Brief summary"));

        // Verify content:encoded is parsed
        assert!(!entry.content.is_empty());
        assert_eq!(entry.content[0].content_type.as_deref(), Some("text/html"));
        assert!(entry.content[0].value.contains("Full"));
        assert!(entry.content[0].value.contains("HTML"));
    }

    #[test]
    fn test_parse_rss10_with_syndication() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/"
                 xmlns:syn="http://purl.org/rss/1.0/modules/syndication/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
                <syn:updatePeriod>hourly</syn:updatePeriod>
                <syn:updateFrequency>2</syn:updateFrequency>
                <syn:updateBase>2024-01-01T00:00:00Z</syn:updateBase>
            </channel>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert!(feed.feed.syndication.is_some());

        let syn = feed.feed.syndication.as_ref().unwrap();
        assert_eq!(
            syn.update_period,
            Some(crate::namespace::syndication::UpdatePeriod::Hourly)
        );
        assert_eq!(syn.update_frequency, Some("2".to_string()));
        assert_eq!(syn.update_base.as_deref(), Some("2024-01-01T00:00:00Z"));
    }

    #[test]
    fn test_parse_rss10_with_syndication_sy_prefix() {
        let xml = br#"<?xml version="1.0"?>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                 xmlns="http://purl.org/rss/1.0/"
                 xmlns:sy="http://purl.org/rss/1.0/modules/syndication/">
            <channel rdf:about="http://example.com/">
                <title>Test</title>
                <link>http://example.com</link>
                <description>Test</description>
                <sy:updatePeriod>daily</sy:updatePeriod>
                <sy:updateFrequency>1</sy:updateFrequency>
                <sy:updateBase>2024-06-01T00:00:00Z</sy:updateBase>
            </channel>
        </rdf:RDF>"#;

        let feed = parse_rss10(xml).unwrap();
        assert!(feed.feed.syndication.is_some());

        let syn = feed.feed.syndication.as_ref().unwrap();
        assert_eq!(
            syn.update_period,
            Some(crate::namespace::syndication::UpdatePeriod::Daily)
        );
        assert_eq!(syn.update_frequency, Some("1".to_string()));
        assert_eq!(syn.update_base.as_deref(), Some("2024-06-01T00:00:00Z"));
    }

    #[test]
    fn test_rss10_namespaces_on_rdf_root() {
        let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns="http://purl.org/rss/1.0/"
         xmlns:dc="http://purl.org/dc/elements/1.1/"
         xmlns:syn="http://purl.org/rss/1.0/modules/syndication/">
<channel rdf:about="http://example.com/">
<title>T</title><link>http://example.com/</link><description>D</description>
</channel>
</rdf:RDF>"#;
        let feed = parse_rss10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.namespaces.get("rdf").map(String::as_str),
            Some("http://www.w3.org/1999/02/22-rdf-syntax-ns#")
        );
        assert_eq!(
            feed.namespaces.get("").map(String::as_str),
            Some("http://purl.org/rss/1.0/")
        );
        assert_eq!(
            feed.namespaces.get("dc").map(String::as_str),
            Some("http://purl.org/dc/elements/1.1/")
        );
        assert_eq!(
            feed.namespaces.get("syn").map(String::as_str),
            Some("http://purl.org/rss/1.0/modules/syndication/")
        );
    }

    #[test]
    fn test_rss10_no_namespaces() {
        let xml = br#"<?xml version="1.0"?>
<RDF><channel><title>T</title><link>http://x.com</link><description>D</description></channel></RDF>"#;
        let feed = parse_rss10(xml).unwrap();
        assert!(feed.namespaces.is_empty());
    }

    #[test]
    fn test_rss10_xml_lang_from_rdf_root_propagates_to_items() {
        let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns="http://purl.org/rss/1.0/"
         xml:lang="de">
  <channel rdf:about="http://example.com/">
    <title>Test Feed</title>
    <link>http://example.com/</link>
    <description>Beschreibung</description>
  </channel>
  <item rdf:about="http://example.com/1">
    <title>Artikel</title>
    <link>http://example.com/1</link>
    <description>Inhalt</description>
  </item>
</rdf:RDF>"#;
        let feed = parse_rss10(xml).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            entry.summary_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
    }

    #[test]
    fn test_rss10_item_xml_lang_overrides_rdf_lang() {
        let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns="http://purl.org/rss/1.0/"
         xml:lang="de">
  <channel rdf:about="http://example.com/"><title>T</title><link>http://example.com/</link><description>D</description></channel>
  <item rdf:about="http://example.com/1" xml:lang="fr">
    <title>Titre</title>
    <link>http://example.com/1</link>
    <description>Contenu</description>
  </item>
</rdf:RDF>"#;
        let feed = parse_rss10(xml).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("fr")
        );
    }

    #[test]
    fn test_rss10_no_xml_lang_yields_none() {
        let xml = br#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns="http://purl.org/rss/1.0/">
  <channel rdf:about="http://example.com/"><title>T</title><link>http://example.com/</link><description>D</description></channel>
  <item rdf:about="http://example.com/1">
    <title>Title</title>
    <link>http://example.com/1</link>
    <description>Summary</description>
  </item>
</rdf:RDF>"#;
        let feed = parse_rss10(xml).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert!(entry.title_detail.as_ref().unwrap().language.is_none());
        assert!(entry.summary_detail.as_ref().unwrap().language.is_none());
    }

    #[test]
    fn test_parse_rdf_item_leaves_depth_unchanged() {
        use super::super::common::advance_past_start;
        let xml = b"<item>x</item><s/>";
        for (max_entries, max_depth) in [(0, 100), (10, 2)] {
            let limits = ParserLimits::default()
                .with_max_entries(max_entries)
                .with_max_nesting_depth(max_depth);
            let mut reader = XmlReader::new(&xml[..]);
            let mut buf = Vec::new();
            let element = BytesStart::new("item");
            let mut ctx = RdfCtx {
                xml: XmlCtx {
                    reader: &mut reader,
                    buf: &mut buf,
                    limits: &limits,
                },
                base: BaseUrlContext::new(),
                lang: None,
            };
            advance_past_start(ctx.xml.reader, ctx.xml.buf);
            let mut feed = ParsedFeed::new();
            let mut depth = 3;
            parse_rdf_item(&mut ctx, &element, false, &mut feed, &mut depth);
            assert_eq!(depth, 3, "max_entries={max_entries} max_depth={max_depth}");
        }
    }

    #[test]
    fn test_dispatch_rdf_element_nets_minus_one_for_an_item() {
        use super::super::common::advance_past_start;
        let xml = b"<item><title>x</title></item><s/>";
        let limits = ParserLimits::default();
        let mut reader = XmlReader::new(&xml[..]);
        let mut buf = Vec::new();
        let element = BytesStart::new("item");
        let mut ctx = RdfCtx {
            xml: XmlCtx {
                reader: &mut reader,
                buf: &mut buf,
                limits: &limits,
            },
            base: BaseUrlContext::new(),
            lang: None,
        };
        advance_past_start(ctx.xml.reader, ctx.xml.buf);
        let mut feed = ParsedFeed::new();
        let mut depth = 3;
        dispatch_rdf_element(&mut ctx, &element, false, &mut feed, &mut depth);
        assert_eq!(depth, 2);
        assert_eq!(feed.entries.len(), 1);
    }

    const RDF_NS: &str = r#"xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/""#;

    #[test]
    fn test_rss10_deep_unknown_rdf_element_resyncs_with_bozo() {
        let xml = format!(
            r#"<rdf:RDF {RDF_NS}><channel rdf:about="x"><title>T</title></channel><item rdf:about="i"><title>I</title></item><x><a><b><c><d/></c></b></a></x><item rdf:about="j"><title>J</title></item></rdf:RDF>"#
        );
        let limits = ParserLimits::default().with_max_nesting_depth(4);
        let feed = parse_rss10_with_limits(xml.as_bytes(), limits).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
        assert_eq!(feed.feed.title.as_deref(), Some("T"));
        assert_eq!(feed.entries.len(), 2);
        assert_eq!(feed.entries[1].title.as_deref(), Some("J"));
    }

    #[test]
    fn test_rss10_deep_over_limit_item_resyncs_with_bozo() {
        let xml = format!(
            r#"<rdf:RDF {RDF_NS}><channel rdf:about="x"><title>T</title></channel><item rdf:about="i"><title>I</title></item><item rdf:about="j"><a><b><c><d/></c></b></a></item><image rdf:about="m"><url>http://example.com/l.png</url></image></rdf:RDF>"#
        );
        let limits = ParserLimits::default()
            .with_max_entries(1)
            .with_max_nesting_depth(4);
        let feed = parse_rss10_with_limits(xml.as_bytes(), limits).unwrap();
        assert!(feed.bozo);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].title.as_deref(), Some("I"));
        assert_eq!(
            feed.feed.image.as_ref().map(|i| &*i.url),
            Some("http://example.com/l.png")
        );
    }

    #[test]
    fn test_rss10_self_closing_over_depth_item_sets_bozo_and_continues() {
        let xml =
            format!(r#"<rdf:RDF {RDF_NS}><item rdf:about="i"/><channel rdf:about="x"/></rdf:RDF>"#);
        let limits = ParserLimits::default().with_max_nesting_depth(2);
        let feed = parse_rss10_with_limits(xml.as_bytes(), limits).unwrap();
        assert!(feed.bozo);
        assert!(feed.entries.is_empty());
        assert_eq!(feed.feed.id.as_deref(), Some("x"));
    }

    #[test]
    fn test_rss10_deep_textinput_resyncs_with_bozo() {
        let xml = format!(
            r#"<rdf:RDF {RDF_NS}><channel rdf:about="x"><title>T</title></channel><textinput><a><b><c><d/></c></b></a></textinput><item rdf:about="j"><title>J</title></item></rdf:RDF>"#
        );
        let limits = ParserLimits::default().with_max_nesting_depth(4);
        let feed = parse_rss10_with_limits(xml.as_bytes(), limits).unwrap();
        assert!(feed.bozo);
        assert_eq!(feed.feed.title.as_deref(), Some("T"));
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].title.as_deref(), Some("J"));
    }
}
