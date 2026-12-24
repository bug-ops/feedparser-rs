//! Atom 1.0 parser implementation

use std::{borrow::Cow, ops::ControlFlow};

use jiff::Timestamp;

use crate::{
    ParseOptions, ParserLimits,
    error::{FeedError, Result},
    namespace::namespaces,
    types::{
        Content, Enclosure, Entry, EntryField, FeedVersion, FieldBases, Generator, Link, MimeType,
        ParsedFeed, Person, Source, Tag, TextConstruct, TextType, TypeOrigin, Url,
    },
    util::{base_url::BaseUrlContext, parse_date},
};
use quick_xml::events::{BytesStart, Event, attributes::Attribute};

use super::common::{
    CData, EVENT_BUFFER_CAPACITY, ElementForm, FromAttributes, LimitedCollectionExt,
    MAX_INHERITED_AUTHOR_BYTES, MAX_LANGUAGE_TAG_LEN, Prose, admit_or_skip_entry, attribute_value,
    check_depth, entry_capacity_hint, extract_namespaces, extract_xml_base, extract_xml_lang,
    in_element_scope, inherit_entry_base, inherit_feed_base, inheritable_author_bytes, init_feed,
    keeps_earlier_value, open_tag, push_tag, read_child_event, read_prose_with, read_text,
    read_wrapped_prose, read_xhtml_content, scoped_base, skip_element, skip_to_end,
    skip_to_end_qualified, text_construct_from_content,
};
use super::context::{
    EntryCtx, ImpliedEnds, ItemName, ItemScope, Resync, XmlCtx, XmlReader, parse_with_implied_ends,
};
use super::feed_ns::dispatch_feed_namespace;
use super::item_ns::{
    ItemFormat, RssItem, add_last_author, classify, core_name, dispatch_item_namespace,
};
use super::itunes::{apply_itunes_entry_promotions, apply_itunes_feed_promotions};

/// Feed-tier parse context: XML plumbing plus the read-only xml:base/xml:lang
/// inherited from the `<feed>` root element.
///
/// Never mutates `base` — unlike `EntryCtx`, the feed tier only ever derives
/// child contexts via `base_ctx.child()` for entries, so `base` is a shared
/// reference rather than owned.
struct FeedCtx<'r, 'd, 'p> {
    /// XML event-loop plumbing (reader, buffer, limits).
    xml: XmlCtx<'r, 'd>,
    /// xml:base resolution context inherited from the `<feed>` root element.
    base: &'p BaseUrlContext,
    /// xml:lang inherited by elements that don't declare their own.
    lang: Option<&'p str>,
    /// Length of the stored authors' URIs that the scheme check blanked. It still counts
    /// against the cap on the author data that entries inherit.
    rejected_author_url_bytes: &'p mut usize,
}

/// Namespace URIs whose names are core elements of an Atom entry.
const ATOM_NAMESPACES: &[&str] = &[namespaces::ATOM, "http://purl.org/atom/ns#"];

/// Parse Atom 1.0 feed from raw bytes
///
/// Parses an Atom 1.0 feed in tolerant mode, setting the bozo flag
/// on errors but continuing to extract as much data as possible.
///
/// # Arguments
///
/// * `data` - Raw Atom XML data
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
///     <feed xmlns="http://www.w3.org/2005/Atom">
///         <title>Example Feed</title>
///         <link href="http://example.org/"/>
///         <updated>2024-12-14T10:00:00Z</updated>
///         <id>urn:uuid:60a76c80-d399-11d9-b93C-0003939e0af6</id>
///     </feed>
/// "#;
///
/// let feed = parse_atom10(xml).unwrap();
/// assert_eq!(feed.feed.title.as_deref(), Some("Example Feed"));
/// ```
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "format-specific entry point kept beside the options-based one used by dispatch"
    )
)]
pub fn parse_atom10(data: &[u8]) -> Result<ParsedFeed> {
    parse_atom10_with_limits(data, ParserLimits::default())
}

/// Parse Atom with custom limits
///
/// Relative URI resolution is always enabled; use [`parse_atom10_with_options`] to
/// control it.
pub fn parse_atom10_with_limits(data: &[u8], limits: ParserLimits) -> Result<ParsedFeed> {
    parse_atom10_with_options(
        data,
        &ParseOptions {
            limits,
            ..ParseOptions::default()
        },
        &BaseUrlContext::new(),
    )
}

/// Parse Atom with custom limits and relative URI resolution control
pub fn parse_atom10_with_options(
    data: &[u8],
    options: &ParseOptions,
    base: &BaseUrlContext,
) -> Result<ParsedFeed> {
    let limits = options.limits;
    limits
        .check_feed_size(data.len())
        .map_err(|e| FeedError::InvalidFormat(e.to_string()))?;

    let scope = ItemScope {
        item: "entry",
        naming: ItemName::Namespace(ATOM_NAMESPACES),
        container: "feed",
        fallback_container: None,
        barrier: None,
    };
    Ok(parse_with_implied_ends(scope, |implied| {
        parse_atom10_pass(data, options, base, implied)
    }))
}

/// One parsing pass; also reports whether the reader had to resynchronise.
fn parse_atom10_pass<'a>(
    data: &'a [u8],
    options: &ParseOptions,
    base: &BaseUrlContext,
    implied: Option<ImpliedEnds<'a>>,
) -> (ParsedFeed, Option<Resync>) {
    let limits = &options.limits;
    let mut reader = XmlReader::with_limits(data, limits).with_implied_ends(implied);

    let mut feed = init_feed(FeedVersion::Atom10);
    feed.entries
        .reserve(entry_capacity_hint(data.len(), limits));
    let mut buf = Vec::with_capacity(EVENT_BUFFER_CAPACITY);
    let mut depth: usize = 1;
    let mut base_ctx = base.clone();
    let mut found_feed_element = false;
    let mut rejected_author_url_bytes = 0;

    loop {
        match reader.read_event_into(&mut buf) {
            Event::Start(e) if e.local_name().as_ref() == "feed" => {
                if let Some(xml_base) = extract_xml_base(&e, limits.max_attribute_length) {
                    base_ctx.update_base(&xml_base);
                }

                // Atom uses xml:lang exclusively for language (RFC 4287 has no <language> element).
                let feed_lang = extract_xml_lang(&e, limits.max_attribute_length);
                if let Some(ref lang) = feed_lang {
                    feed.feed.language = Some(lang.as_str().into());
                }

                extract_namespaces(&e, &mut feed, limits);

                // The root's own prefix names the Atom namespace, so a prefixed 0.3 root counts.
                let name = e.name();
                let root_prefix = name.as_ref().split_once(':').map_or("", |(p, _)| p);
                if feed
                    .namespaces
                    .get(root_prefix)
                    .is_some_and(|uri| uri == "http://purl.org/atom/ns#")
                {
                    feed.version = FeedVersion::Atom03;
                }

                found_feed_element = true;
                depth += 1;
                if let Err(e) = parse_feed_element(
                    &mut reader,
                    &mut feed,
                    limits,
                    &mut depth,
                    &base_ctx,
                    feed_lang.as_deref(),
                    &mut rejected_author_url_bytes,
                ) {
                    feed.bozo = true;
                    feed.bozo_exception = Some(e.to_string());
                }
                // Post-process: iTunes subtitle/summary always win (order-independent)
                apply_itunes_feed_promotions(&mut feed.feed);
                // #274: promote feed.id → feed.link when no explicit link was found
                if feed.feed.link.is_none()
                    && let Some(id) = feed.feed.id.as_deref()
                {
                    feed.feed.link = Some(id.into());
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => {
                if !found_feed_element && !reader.ended_by_error() {
                    feed.bozo = true;
                    feed.bozo_exception =
                        Some("Feed is truncated or has unclosed XML elements".to_string());
                }
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    inherit_feed_authors(&mut feed, rejected_author_url_bytes);
    inherit_feed_base(&mut feed.feed, base_ctx.base());

    reader.report_defects(&mut feed);

    (feed, reader.into_resync())
}

/// RFC 4287 §4.1.2: entries with no authors inherit feed-level authors, unless that
/// data exceeds [`MAX_INHERITED_AUTHOR_BYTES`].
fn inherit_feed_authors(feed: &mut ParsedFeed, rejected_url_bytes: usize) {
    let meta = &feed.feed;
    if meta.authors.is_empty()
        || inheritable_author_bytes(&meta.authors, meta.author.as_deref()) + rejected_url_bytes
            > MAX_INHERITED_AUTHOR_BYTES
    {
        return;
    }
    for entry in &mut feed.entries {
        if entry.authors.is_empty() {
            entry.authors.clone_from(&meta.authors);
            if entry.author.is_none() {
                entry.author.clone_from(&meta.author);
            }
        }
    }
}

/// Record a feed-level field parse failure as bozo instead of propagating it.
///
/// Invariant: feed-level field parse failures must not abort sibling `<entry>`
/// recovery — mirrors the catch-and-continue already applied to `<entry>` parsing
/// (see `parse_feed_entry`).
///
/// First error wins: `bozo_exception` is only set the first time, matching the
/// convention used by `parse_feed_entry`, so a later, less informative failure
/// does not clobber the original diagnostic.
fn record_feed_bozo(feed: &mut ParsedFeed, err: &FeedError) {
    if !feed.bozo {
        feed.bozo_exception = Some(err.to_string());
    }
    feed.bozo = true;
}

/// Recover from a feed-level field parse error caught by `parse_feed_element`.
///
/// Records the error as bozo (see [`record_feed_bozo`]), then drains the reader to
/// `tag`'s own closing tag and restores `depth` to its pre-dispatch value. Without
/// draining, a partially-consumed container's leftover children would be read next
/// by the enclosing loop and misdispatched as if they were real feed-level siblings,
/// silently overwriting unrelated feed metadata (#463).
fn recover_feed_field_error(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    tag: &[u8],
    depth: &mut usize,
    depth_before: usize,
    feed: &mut ParsedFeed,
    err: &FeedError,
) {
    record_feed_bozo(feed, err);
    skip_to_end_qualified(reader, buf, tag);
    *depth = depth_before;
}

/// `FeedCtx`-taking wrapper around [`recover_feed_field_error`], so
/// `dispatch_feed_tag`'s call sites don't each need to spell out
/// `ctx.xml.reader, ctx.xml.buf` inline.
fn recover_feed_error(
    ctx: &mut FeedCtx,
    tag: &[u8],
    depth: &mut usize,
    depth_before: usize,
    feed: &mut ParsedFeed,
    err: &FeedError,
) {
    recover_feed_field_error(
        ctx.xml.reader,
        ctx.xml.buf,
        tag,
        depth,
        depth_before,
        feed,
        err,
    );
}

/// Parse <feed> element
fn parse_feed_element(
    reader: &mut XmlReader<'_>,
    feed: &mut ParsedFeed,
    limits: &ParserLimits,
    depth: &mut usize,
    base_ctx: &BaseUrlContext,
    feed_lang: Option<&str>,
    rejected_author_url_bytes: &mut usize,
) -> Result<()> {
    let mut buf = Vec::with_capacity(EVENT_BUFFER_CAPACITY);
    let mut ctx = FeedCtx {
        xml: XmlCtx {
            reader,
            buf: &mut buf,
            limits,
        },
        base: base_ctx,
        lang: feed_lang,
        rejected_author_url_bytes,
    };

    loop {
        match ctx.xml.reader.read_event_into(ctx.xml.buf) {
            ref event if let Some((e, form)) = open_tag(event) => {
                *depth += 1;
                check_depth(*depth, ctx.xml.limits.max_nesting_depth)?;

                let element = e.to_owned();
                let base = scoped_base(ctx.base, &element, ctx.xml.limits.max_attribute_length);
                let mut child = FeedCtx {
                    xml: ctx.xml.reborrow(),
                    base: &base,
                    lang: ctx.lang,
                    rejected_author_url_bytes: &mut *ctx.rejected_author_url_bytes,
                };
                dispatch_feed_tag(&mut child, &element, feed, depth, form);
                *depth = depth.saturating_sub(1);
            }
            Event::End(e) if e.local_name().as_ref() == "feed" => break,
            Event::Eof => {
                // An XML error that ended reading is the better reason.
                if !ctx.xml.reader.ended_by_error() {
                    feed.bozo = true;
                    feed.bozo_exception =
                        Some("Feed is truncated or has unclosed XML elements".to_string());
                }
                break;
            }
            _ => {}
        }
        ctx.xml.buf.clear();
    }

    Ok(())
}

/// Dispatch a single `<feed>` child element to its handler.
///
/// No branch changes `depth` on its own account: the caller decrements it once.
fn dispatch_feed_tag(
    ctx: &mut FeedCtx,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: &mut usize,
    form: ElementForm,
) {
    // Snapshot of `depth` after entering this element: restored after a caught
    // error so a partially consumed nested element can never leak a leftover
    // increment into the caller's own depth bookkeeping.
    let depth_before = *depth;

    let name = element.name();
    let qname = name.as_ref();
    let namespace = classify(qname, ATOM_NAMESPACES, ctx.xml.reader);
    match core_name(qname, &namespace) {
        local @ ("title" | "subtitle" | "tagline" | "id" | "updated" | "modified" | "published"
        | "issued" | "rights" | "copyright" | "generator" | "icon" | "logo")
            if !form.is_empty() =>
        {
            parse_feed_core_text(ctx, local, element, feed);
        }
        local @ ("link" | "category") => {
            parse_feed_link_or_category(ctx, local, element, feed, form);
        }
        local @ ("author" | "contributor") if !form.is_empty() => {
            parse_feed_person(ctx, local, feed, depth);
        }
        _ if ctx
            .xml
            .reader
            .names_item_in_scope(qname, "entry", ATOM_NAMESPACES) =>
        {
            parse_feed_entry(ctx, element, feed, depth, form);
        }
        _ => {
            if let Err(e) = dispatch_feed_namespace(
                &mut ctx.xml,
                ctx.base,
                namespace,
                element,
                feed,
                depth,
                form,
            ) {
                recover_feed_error(ctx, qname.as_bytes(), depth, depth_before, feed, &e);
            }
        }
    }
}

/// Stores a date and its source string; an empty element changes nothing.
fn set_date(date: &mut Option<Timestamp>, source: &mut Option<String>, text: String) {
    if text.is_empty() {
        return;
    }
    *date = parse_date(&text);
    *source = Some(text);
}

/// Parse core text-valued feed elements: title, subtitle/tagline, id, updated/modified,
/// published/issued, rights/copyright, generator, icon, logo.
fn parse_feed_core_text(
    ctx: &mut FeedCtx,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
) {
    match local.as_bytes() {
        b"title" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, feed.feed.title.as_deref()) {
                feed.feed.set_title(text);
            }
        }
        b"subtitle" | b"tagline" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, feed.feed.subtitle.as_deref()) {
                feed.feed.set_subtitle(text);
            }
        }
        b"id" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            if !text.is_empty() {
                feed.feed.id = Some(ctx.base.resolve_reference_or_keep(text));
            }
        }
        b"updated" | b"modified" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            set_date(&mut feed.feed.updated, &mut feed.feed.updated_str, text);
        }
        b"published" | b"issued" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            set_date(&mut feed.feed.published, &mut feed.feed.published_str, text);
        }
        b"generator" => {
            let mut generator =
                parse_generator(ctx.xml.reader, ctx.xml.buf, element, ctx.xml.limits);
            generator.href = generator
                .href
                .map(|href| ctx.base.resolve_reference_or_keep(href.into_inner()).into());
            let kept = feed.feed.generator_detail.as_ref();
            let kept = kept.and_then(|kept| kept.href.as_ref());
            let blanks_href = generator
                .href
                .as_ref()
                .is_some_and(|href| !href.may_replace(kept));
            if !blanks_href && !keeps_earlier_value(&generator.name, feed.feed.generator.as_deref())
            {
                feed.feed.set_generator(generator);
            }
        }
        b"icon" => {
            let url = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            if !url.is_empty() {
                Url::new(ctx.base.resolve_safe(&url)).store_in(&mut feed.feed.icon);
            }
        }
        b"logo" => {
            let url = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            if !url.is_empty() {
                Url::new(ctx.base.resolve_safe(&url)).store_in(&mut feed.feed.logo);
            }
        }
        b"rights" | b"copyright" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, feed.feed.rights.as_deref()) {
                feed.feed.set_rights(text);
            }
        }
        _ => {}
    }
}

/// Parse feed-level `<link>` and `<category>` elements.
fn parse_feed_link_or_category(
    ctx: &mut FeedCtx,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    form: ElementForm,
) {
    match local.as_bytes() {
        b"link" => {
            if let Some(mut link) = Link::from_attributes(
                element.attributes().flatten(),
                ctx.xml.limits.max_attribute_length,
            ) {
                link.href = ctx.base.resolve_safe(&link.href).into();
                // An empty target must not mask a later link.
                if link.href.is_empty() {
                    if !form.is_empty() {
                        skip_to_end(ctx.xml.reader, ctx.xml.buf, b"link");
                    }
                    return;
                }

                if feed.feed.link.is_none() && link.rel.as_deref() == Some("alternate") {
                    feed.feed.link = Some(link.href.clone());
                }
                if feed.feed.license.is_none() && link.rel.as_deref() == Some("license") {
                    feed.feed.license = Some(link.href.clone());
                }
                if feed.feed.next_url.is_none() && link.rel.as_deref() == Some("next") {
                    feed.feed.next_url = Some(link.href.clone());
                }
                feed.feed
                    .links
                    .try_push_limited(link, ctx.xml.limits.max_links_per_feed);
            }
            if !form.is_empty() {
                skip_to_end(ctx.xml.reader, ctx.xml.buf, b"link");
            }
        }
        b"category" => {
            if let Some(tag) = Tag::from_attributes(
                element.attributes().flatten(),
                ctx.xml.limits.max_attribute_length,
            ) {
                push_tag(&mut feed.feed.tags, tag, ctx.xml.limits.max_tags);
            }
            if !form.is_empty() {
                skip_to_end(ctx.xml.reader, ctx.xml.buf, b"category");
            }
        }
        _ => {}
    }
}

/// Parse feed-level `<author>` and `<contributor>` elements.
fn parse_feed_person(ctx: &mut FeedCtx, local: &str, feed: &mut ParsedFeed, depth: &mut usize) {
    let Ok((person, rejected_uri_bytes)) =
        parse_person(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth, ctx.base)
    else {
        return;
    };
    if is_blank_person(&person, rejected_uri_bytes) {
        return;
    }
    if local == "contributor" {
        feed.feed
            .contributors
            .try_push_limited(person, ctx.xml.limits.max_contributors);
        return;
    }
    if feed.feed.author.is_none() {
        feed.feed.set_author(person.clone());
    }
    if feed
        .feed
        .authors
        .try_push_limited(person, ctx.xml.limits.max_authors)
    {
        *ctx.rejected_author_url_bytes += rejected_uri_bytes;
    }
}

/// Applies the entry limit to a feed-level `<entry>`.
///
/// `Break` means [`parse_feed_entry`] must return without parsing the entry.
fn admit_feed_entry(
    ctx: &mut FeedCtx,
    tag: &[u8],
    feed: &mut ParsedFeed,
    depth: usize,
    form: ElementForm,
) -> ControlFlow<()> {
    if form.is_empty() {
        return if feed.admits_entry(ctx.xml.limits) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        };
    }
    match admit_or_skip_entry(feed, ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth) {
        Ok(true) => ControlFlow::Continue(()),
        Ok(false) => ControlFlow::Break(()),
        Err(e) => {
            // `skip_element` inside `admit_or_skip_entry` failed (nesting overflow or
            // ill-formed XML while skipping an over-limit entry) — record bozo and
            // resync to </entry> instead of letting the error abort the whole feed
            // (same invariant as #463's field-level fix, reached via a different
            // path). `admit_or_skip_entry` already set `feed.bozo` before attempting
            // the skip, so first-error-wins naturally keeps "Entry limit exceeded".
            if !feed.bozo {
                feed.bozo_exception = Some(e.to_string());
            }
            feed.bozo = true;
            skip_to_end_qualified(ctx.xml.reader, ctx.xml.buf, tag);
            ControlFlow::Break(())
        }
    }
}

/// Parse a feed-level `<entry>` element and push it onto `feed.entries`.
///
/// Leaves `depth` as it found it: the event loop that incremented it for the entry's
/// start tag owns the single matching decrement. An over-limit entry is skipped, and a
/// failure while skipping it is recorded as bozo instead of propagated (#463).
fn parse_feed_entry(
    ctx: &mut FeedCtx,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: &mut usize,
    form: ElementForm,
) {
    let name = element.name();
    let tag = name.as_ref().as_bytes();
    if admit_feed_entry(ctx, tag, feed, *depth, form).is_break() {
        return;
    }

    // Entry-level xml:lang overrides feed-level; fall back to feed_lang.
    let entry_lang_owned = extract_xml_lang(element, ctx.xml.limits.max_attribute_length);
    let effective_lang = entry_lang_owned.as_deref().or(ctx.lang);

    let depth_before = *depth;
    match parse_entry(&mut ctx.xml, depth, ctx.base, effective_lang, form) {
        Ok((mut entry, bozo_reason)) => {
            if let Some(reason) = bozo_reason
                && !feed.bozo
            {
                feed.bozo = true;
                feed.bozo_exception = Some(reason.to_string());
            }
            if entry.summary.is_none()
                && let Some(content) = entry.content.first()
            {
                entry.summary = Some(content.value.clone());
                entry.summary_detail =
                    Some(text_construct_from_content(content, TypeOrigin::Declared));
            }
            // #278: dc:creator fallback for author
            if entry.author.is_none()
                && let Some(dc) = &entry.dc_creator
            {
                entry.author = Some(dc.clone());
            }
            // #273: promote entry.id → entry.link when no explicit link
            promote_entry_id_to_link(&mut entry);
            // #275: fallback entry.updated from entry.published
            promote_entry_published_to_updated(&mut entry);
            // Post-process: iTunes subtitle/summary promotion (order-independent)
            apply_itunes_entry_promotions(&mut entry);
            inherit_entry_base(&mut entry, ctx.base.base());
            feed.entries.push(entry);
        }
        Err(e) => {
            // `parse_entry` failed partway through the entry's own content (e.g. a
            // malformed entity in one of its fields) and left the reader positioned
            // mid-entry. Without draining, the entry's remaining children — several
            // of which share tag names with real feed-level fields (`title`, `link`,
            // `category`) — would be read next by the enclosing `parse_feed_element`
            // loop and misdispatched as feed siblings, corrupting feed metadata with
            // values ripped out of this entry (#463 S3).
            if !feed.bozo {
                feed.bozo_exception = Some(e.to_string());
            }
            feed.bozo = true;
            skip_to_end_qualified(ctx.xml.reader, ctx.xml.buf, tag);
            *depth = depth_before;
        }
    }
}

/// Parse <entry> element
///
/// Returns `(entry, bozo_reason)`; see [`EntryCtx::bozo_reason`].
fn parse_entry(
    xml: &mut XmlCtx,
    depth: &mut usize,
    base_ctx: &BaseUrlContext,
    entry_lang: Option<&str>,
    form: ElementForm,
) -> Result<(Entry, Option<&'static str>)> {
    let mut entry = Entry::with_capacity();
    let mut ctx = EntryCtx {
        xml: xml.reborrow(),
        base: base_ctx,
        lang: entry_lang,
        bozo_reason: None,
    };

    loop {
        match read_child_event(ctx.xml.reader, ctx.xml.buf, form) {
            ref event if let Some((e, form)) = open_tag(event) => {
                *depth += 1;
                check_depth(*depth, ctx.xml.limits.max_nesting_depth)?;

                let element = e.to_owned();
                in_element_scope(&mut ctx, &element, |ctx| {
                    parse_entry_child(ctx, &element, &mut entry, *depth, form)
                })?;
                *depth = depth.saturating_sub(1);
            }
            Event::End(e) if e.local_name().as_ref() == "entry" => break,
            Event::Eof => break,
            _ => {}
        }
        ctx.xml.buf.clear();
    }

    Ok((entry, ctx.bozo_reason))
}

/// Reads one child of `<entry>`: a core Atom element, else by its namespace.
fn parse_entry_child(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<()> {
    let name = element.name();
    let qname = name.as_ref();
    let namespace = classify(qname, ATOM_NAMESPACES, ctx.xml.reader);
    match core_name(qname, &namespace) {
        local @ ("title" | "id" | "updated" | "modified" | "published" | "issued" | "created"
        | "subtitle" | "tagline" | "rights" | "copyright" | "summary")
            if !form.is_empty() =>
        {
            parse_entry_core_text(ctx, local, element, entry);
        }
        "content" => parse_entry_content(ctx, element, entry, form),
        "link" => parse_entry_link(ctx, element, entry, form),
        "category" => parse_entry_category(ctx, element, entry, form),
        local @ ("author" | "contributor") if !form.is_empty() => {
            parse_entry_person(ctx, &ItemFormat::Atom, local, entry, depth);
        }
        "source" if !form.is_empty() => {
            let mut depth = depth;
            if let Ok(source) = parse_atom_source(
                ctx.xml.reader,
                ctx.xml.buf,
                ctx.xml.limits,
                &mut depth,
                ctx.base,
                &mut entry.bases,
            ) {
                entry.source = Some(source);
            }
        }
        _ => dispatch_item_namespace(
            ctx,
            &mut ItemFormat::Atom,
            namespace,
            element,
            entry,
            depth,
            form,
        )?,
    }
    Ok(())
}

/// Reads an `atom:*` element found inside an RSS item, where the last value wins.
///
/// Returns `false`, leaving the reader untouched, for an element that is not read.
pub(super) fn parse_rss_atom_element(
    ctx: &mut EntryCtx,
    format: &mut ItemFormat<'_>,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> bool {
    let ItemFormat::Rss(item) = format else {
        return false;
    };
    match local {
        "id" if !form.is_empty() => {
            let id = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            if !id.is_empty() {
                entry.id = Some(ctx.base.resolve_reference_or_keep(id).into());
                if item.guid_is_permalink.is_some() {
                    item.guid_is_permalink = Some(false);
                }
            }
        }
        "title" | "updated" | "modified" | "published" | "issued" | "created" | "subtitle"
        | "rights" | "summary"
            if !form.is_empty() =>
        {
            parse_entry_core_text(ctx, local, element, entry);
        }
        "content" => parse_entry_content(ctx, element, entry, form),
        "link" => parse_rss_atom_link(ctx, item, element, entry, form),
        "category" => parse_entry_category(ctx, element, entry, form),
        "author" | "contributor" if !form.is_empty() => {
            parse_entry_person(ctx, format, local, entry, depth);
        }
        _ => return false,
    }
    true
}

/// Reads an `atom:link` of an RSS item: an alternate sets `entry.link`.
fn parse_rss_atom_link(
    ctx: &mut EntryCtx,
    item: &mut RssItem,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) {
    let Some(link) = read_link(ctx, element, form) else {
        return;
    };
    let limits = ctx.xml.limits;
    match link.rel.as_deref() {
        Some("alternate") => item.set_alternate(entry, link, limits.max_links_per_entry),
        Some("enclosure") => {
            let enclosure = enclosure_of(&link);
            item.add_atom_enclosure(entry, link, enclosure, limits);
        }
        rel => {
            if rel == Some("license") && entry.license.is_none() {
                entry.license = Some(link.href.clone());
            }
            entry
                .links
                .try_push_limited(link, limits.max_links_per_entry);
        }
    }
}

/// Parse core text-valued entry elements: title, id, updated/modified,
/// published/issued, created, subtitle/tagline, rights/copyright, summary.
fn parse_entry_core_text(
    ctx: &mut EntryCtx,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
) {
    match local.as_bytes() {
        b"title" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, entry.title.as_deref()) {
                entry.set_title(text);
            }
        }
        b"id" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            // An empty id would also be promoted to an empty permalink.
            if !text.is_empty() {
                entry.id = Some(ctx.base.resolve_reference_or_keep(text).into());
            }
        }
        b"updated" | b"modified" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            set_date(&mut entry.updated, &mut entry.updated_str, text);
        }
        b"published" | b"issued" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            set_date(&mut entry.published, &mut entry.published_str, text);
        }
        b"created" => {
            let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            set_date(&mut entry.created, &mut entry.created_str, text);
        }
        b"subtitle" | b"tagline" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, entry.subtitle.as_deref()) {
                entry.set_subtitle(text);
            }
        }
        b"rights" | b"copyright" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !keeps_earlier_value(&text.value, entry.rights.as_deref()) {
                entry.set_rights(text);
            }
        }
        b"summary" => {
            let text = parse_text_construct(&mut ctx.xml, element, ctx.lang, ctx.base);
            if !text.value.is_empty() {
                entry.set_summary(text);
            }
        }
        _ => {}
    }
}

/// Parse an entry-level `<content>` element (inline or out-of-line, RFC 4287 §4.1.3.2).
fn parse_entry_content(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) {
    if form.is_empty() {
        if let Some(content) = parse_content_empty(element, ctx.xml.limits, ctx.lang, ctx.base) {
            entry
                .content
                .try_push_limited(content, ctx.xml.limits.max_content_blocks);
        }
    } else {
        let content = parse_content(ctx, element);
        // An xhtml block without its div is already a recorded defect; it keeps its record.
        let is_xhtml = content.content_type.as_deref() == Some("application/xhtml+xml");
        if !content.value.is_empty() || content.src.is_some() || is_xhtml {
            entry
                .content
                .try_push_limited(content, ctx.xml.limits.max_content_blocks);
        }
    }
}

/// Resolves a link target, or `None` when nothing is left: an empty `href` with no base
/// to stand for, or a URL blocked as unsafe.
fn resolve_link_href(base: &BaseUrlContext, href: &str) -> Option<String> {
    let resolved = base.resolve_safe(href);
    (!resolved.is_empty()).then_some(resolved)
}

/// Reads a `<link>` with a resolved target, consuming the element.
fn read_link(ctx: &mut EntryCtx, element: &BytesStart<'_>, form: ElementForm) -> Option<Link> {
    let link = Link::from_attributes(
        element.attributes().flatten(),
        ctx.xml.limits.max_attribute_length,
    )
    .and_then(|mut link| {
        link.href = resolve_link_href(ctx.base, &link.href)?.into();
        Some(link)
    });
    if !form.is_empty() {
        skip_to_end(ctx.xml.reader, ctx.xml.buf, b"link");
    }
    link
}

fn enclosure_of(link: &Link) -> Enclosure {
    Enclosure {
        url: link.href.clone(),
        length: link.length.clone(),
        enclosure_type: link.link_type.clone(),
        title: None,
        duration: None,
        ..Enclosure::default()
    }
}

/// Parse an entry-level `<link>` element.
fn parse_entry_link(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) {
    let Some(link) = read_link(ctx, element, form) else {
        return;
    };
    if entry.link.is_none() && link.rel.as_deref() == Some("alternate") {
        entry.link = Some(link.href.clone());
    }
    if entry.license.is_none() && link.rel.as_deref() == Some("license") {
        entry.license = Some(link.href.clone());
    }
    if link.rel.as_deref() == Some("enclosure") {
        entry
            .enclosures
            .try_push_limited(enclosure_of(&link), ctx.xml.limits.max_enclosures);
    }
    entry
        .links
        .try_push_limited(link, ctx.xml.limits.max_links_per_entry);
}

/// Parse an entry-level `<category>` element.
fn parse_entry_category(
    ctx: &mut EntryCtx,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) {
    if let Some(tag) = Tag::from_attributes(
        element.attributes().flatten(),
        ctx.xml.limits.max_attribute_length,
    ) {
        push_tag(&mut entry.tags, tag, ctx.xml.limits.max_tags);
    }
    if !form.is_empty() {
        skip_to_end(ctx.xml.reader, ctx.xml.buf, b"category");
    }
}

/// Parse entry-level `<author>` and `<contributor>` elements.
fn parse_entry_person(
    ctx: &mut EntryCtx,
    format: &ItemFormat<'_>,
    local: &str,
    entry: &mut Entry,
    depth: usize,
) {
    let mut depth = depth;
    let Ok((person, rejected_uri_bytes)) = parse_person(
        ctx.xml.reader,
        ctx.xml.buf,
        ctx.xml.limits,
        &mut depth,
        ctx.base,
    ) else {
        return;
    };
    if is_blank_person(&person, rejected_uri_bytes) {
        return;
    }
    if local == "contributor" {
        entry
            .contributors
            .try_push_limited(person, ctx.xml.limits.max_contributors);
    } else if matches!(format, ItemFormat::Rss(_)) {
        add_last_author(entry, person, ctx.xml.limits.max_authors);
    } else {
        if entry.author.is_none() {
            entry.set_author(person.clone());
        }
        entry
            .authors
            .try_push_limited(person, ctx.xml.limits.max_authors);
    }
}

/// Promote entry.id → entry.link when no explicit `<link>` is present (#273).
///
/// Sets `guidislink = Some(true)` when link is promoted from id, `Some(false)` when
/// an explicit `<link>` was present. `guidislink` remains `None` when no `<id>` exists.
fn promote_entry_id_to_link(entry: &mut Entry) {
    if let Some(id) = entry.id.as_deref() {
        if entry.link.is_none() {
            entry.link = Some(id.into());
            entry.guidislink = Some(true);
        } else {
            entry.guidislink = Some(false);
        }
    }
}

/// Fallback entry.updated from entry.published when `<updated>` is absent (#275).
fn promote_entry_published_to_updated(entry: &mut Entry) {
    if entry.updated.is_none() {
        entry.updated = entry.published;
        if entry.published_str.is_some() && entry.updated_str.as_deref().is_none_or(str::is_empty) {
            entry.updated_str.clone_from(&entry.published_str);
        }
    }
}

/// Value of an element's `xml:lang`, absent when longer than [`MAX_LANGUAGE_TAG_LEN`].
fn capped_lang(attr: &Attribute<'_>) -> Option<String> {
    Some(attribute_value(attr))
        .filter(|value| value.len() <= MAX_LANGUAGE_TAG_LEN)
        .map(Cow::into_owned)
}

/// Plain text constructs keep CDATA literal; every other declared type is markup.
fn cdata_meaning(declared: TextType) -> CData {
    if declared == TextType::Text {
        CData::Literal
    } else {
        CData::Markup
    }
}

/// Reads the `title` or `rights` of a `<source>` by its declared type, absent meaning
/// HTML: these values have no detail, so they are sanitized when they hold markup.
/// Returns the value with its base, read where `base` is in effect.
fn read_source_prose(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    element: &quick_xml::events::BytesStart<'_>,
    base: &BaseUrlContext,
) -> (String, Option<String>) {
    let declared = element
        .attributes()
        .flatten()
        .filter(|attr| attr.value.len() <= limits.max_attribute_length)
        .find(|attr| attr.key.as_ref() == "type")
        .map_or(TextType::Html, |attr| {
            TextType::from_type_attr(attr.value.as_ref())
        });
    if declared == TextType::Xhtml {
        let xhtml = read_wrapped_prose(reader, buf, limits);
        let base = xhtml.base_within(base);
        return (xhtml.value, base);
    }
    let value = read_prose_with(reader, buf, limits, cdata_meaning(declared)).into_string();
    (value, base.base().map(String::from))
}

/// Parse Atom text construct (title, summary, rights, etc.)
///
/// Called from both the feed tier (`FeedCtx` has no `namespaces`) and the entry
/// tier, so it takes a bare `XmlCtx` rather than `EntryCtx`.
fn parse_text_construct(
    xml: &mut XmlCtx,
    e: &quick_xml::events::BytesStart,
    lang: Option<&str>,
    base_ctx: &BaseUrlContext,
) -> TextConstruct {
    // RFC 4287 §3.1.1: an absent `type` attribute means "text".
    let mut content_type = TextType::Text;
    let mut elem_lang: Option<String> = None;

    for attr in e.attributes().flatten() {
        if attr.value.len() > xml.limits.max_attribute_length {
            continue;
        }
        match attr.key.as_ref() {
            "type" => content_type = TextType::from_type_attr(attr.value.as_ref()),
            "xml:lang" | "lang" => elem_lang = capped_lang(&attr).or(elem_lang),
            _ => {}
        }
    }

    let (value, content_type, base) = match content_type {
        TextType::Xhtml => {
            let xhtml = read_xhtml_content(xml.reader, xml.buf, xml.limits);
            let base = xhtml.base_within(base_ctx);
            (xhtml.value, TextType::Xhtml, base)
        }
        declared => {
            let prose = read_prose_with(xml.reader, xml.buf, xml.limits, cdata_meaning(declared));
            let (value, content_type) = prose.typed(declared);
            (value, content_type, base_ctx.base().map(String::from))
        }
    };

    // Element-level xml:lang overrides parent lang; empty string clears it (XML spec)
    let effective_lang = match &elem_lang {
        Some(l) if l.is_empty() => None,
        Some(l) => Some(l.as_str()),
        None => lang,
    };

    TextConstruct {
        value,
        content_type,
        language: effective_lang.filter(|s| !s.is_empty()).map(Into::into),
        base: base.map(Into::into),
        origin: TypeOrigin::Declared,
    }
}

/// Parse <person> element (author, contributor).
///
/// Also returns the length of the rejected `<uri>` that left the person's URI blank, zero
/// otherwise.
pub(super) fn parse_person(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: &mut usize,
    base: &BaseUrlContext,
) -> Result<(Person, usize)> {
    let mut name = None;
    let mut email = None;
    let mut uri: Option<Url> = None;
    let mut rejected_uri_bytes = 0;

    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) => {
                *depth += 1;
                check_depth(*depth, limits.max_nesting_depth)?;

                match e.local_name().as_ref() {
                    "name" => name = Some(read_text(reader, buf, limits).into()),
                    "email" => email = Some(read_text(reader, buf, limits).into()),
                    "uri" => {
                        let base = scoped_base(base, &e, limits.max_attribute_length);
                        let text = base.resolve_reference_or_keep(read_text(reader, buf, limits));
                        let length = text.len();
                        let accepted = Url::accepted(text);
                        let rejected = if accepted.is_none() { length } else { 0 };
                        let url = accepted.unwrap_or_default();
                        if url.may_replace(uri.as_ref()) {
                            uri = Some(url);
                            rejected_uri_bytes = rejected;
                        }
                    }
                    _ => skip_element(reader, buf, limits, *depth)?,
                }
                *depth = depth.saturating_sub(1);
            }
            Event::End(e)
                if e.local_name().as_ref() == "author"
                    || e.local_name().as_ref() == "contributor" =>
            {
                break;
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    let person = Person {
        name,
        email,
        uri,
        avatar: None,
        ..Person::default()
    };
    Ok((person, rejected_uri_bytes))
}

/// Whether a person element carried no name, email or URI at all. A rejected URI, which
/// `person` holds blank, still counts.
pub(super) fn is_blank_person(person: &Person, rejected_uri_bytes: usize) -> bool {
    rejected_uri_bytes == 0
        && person.name.as_deref().is_none_or(str::is_empty)
        && person.email.as_deref().is_none_or(str::is_empty)
        && person.uri.as_deref().is_none_or(str::is_empty)
}

/// Parse <generator> element
fn parse_generator(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    e: &quick_xml::events::BytesStart,
    limits: &ParserLimits,
) -> Generator {
    let mut uri = None;
    let mut version = None;

    for attr in e.attributes().flatten() {
        if attr.value.len() > limits.max_attribute_length {
            continue;
        }
        match attr.key.as_ref() {
            "uri" => uri = Some(attribute_value(&attr).into_owned()),
            "version" => version = Some(attribute_value(&attr).into_owned().into()),
            _ => {}
        }
    }

    Generator {
        name: read_text(reader, buf, limits),
        href: uri.map(Into::into),
        version,
    }
}

/// Parse <content> element
///
/// Only called from the entry tier (single call site), so it takes `EntryCtx`
/// directly rather than a bare `XmlCtx` plus separate `lang`/`base` params.
fn parse_content(ctx: &mut EntryCtx, e: &quick_xml::events::BytesStart) -> Content {
    let mut content_type = None;
    let mut is_xhtml = false;
    let mut src = None;
    let mut elem_lang: Option<String> = None;

    for attr in e.attributes().flatten() {
        if attr.value.len() > ctx.xml.limits.max_attribute_length {
            continue;
        }
        match attr.key.as_ref() {
            "type" => {
                let normalized = normalize_atom_content_type(attr.value.as_ref());
                is_xhtml = normalized == "application/xhtml+xml";
                content_type = Some(normalized.into());
            }
            "src" => src = Some(attribute_value(&attr).into_owned()),
            "xml:lang" | "lang" => elem_lang = capped_lang(&attr).or(elem_lang),
            _ => {}
        }
    }

    // RFC 4287 §4.1.3.1: absent `type` defaults to "text"; keep `Content.content_type`
    // populated so downstream sanitization is never bypassed by a missing type.
    let content_type = content_type.or_else(|| Some(MimeType::TEXT_PLAIN.into()));

    // Element-level xml:lang overrides parent lang; empty string clears it (XML spec)
    let effective_lang = match &elem_lang {
        Some(l) if l.is_empty() => None,
        Some(l) => Some(l.as_str()),
        None => ctx.lang,
    };
    let effective_base = ctx.base.base().map(Url::from);

    // RFC 4287 §4.1.3.2: when src is present, content is out-of-line; value is empty.
    if src.is_some() {
        skip_to_end(ctx.xml.reader, ctx.xml.buf, b"content");
        return Content {
            value: String::new(),
            content_type,
            language: effective_lang.filter(|s| !s.is_empty()).map(Into::into),
            base: effective_base,
            src: src.map(Into::into),
        };
    }

    let mut base = effective_base;
    let (value, content_type) = if is_xhtml {
        let xhtml = read_xhtml_content(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
        base = xhtml.base_within(ctx.base).map(Into::into);
        (xhtml.value, content_type)
    } else {
        let cdata = if content_type.as_deref() == Some(MimeType::TEXT_PLAIN) {
            CData::Literal
        } else {
            CData::Markup
        };
        match read_prose_with(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, cdata) {
            Prose::Text(value) => (value, content_type),
            Prose::Markup(value) => (value, Some("application/xhtml+xml".into())),
        }
    };

    Content {
        value,
        content_type,
        language: effective_lang.filter(|s| !s.is_empty()).map(Into::into),
        base,
        src: None,
    }
}

/// Normalize an Atom `content`/`text` construct `type` attribute to a MIME string.
///
/// Case-insensitively maps the RFC 4287 keywords (`text`, `html`, `xhtml`) to their
/// MIME equivalents; any other value (including an already-MIME-spelled type like
/// `text/html`) is lowercased and passed through unchanged.
fn normalize_atom_content_type(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "text" => MimeType::TEXT_PLAIN.to_string(),
        "html" => MimeType::TEXT_HTML.to_string(),
        "xhtml" => "application/xhtml+xml".to_string(),
        other => other.to_string(),
    }
}

/// Parse self-closing `<content ... />` elements (out-of-line content with `src` attribute).
///
/// Returns `None` when `src` is absent (empty inline content with no body is not useful).
fn parse_content_empty(
    e: &quick_xml::events::BytesStart,
    limits: &ParserLimits,
    lang: Option<&str>,
    base_ctx: &BaseUrlContext,
) -> Option<Content> {
    let mut content_type = None;
    let mut src = None;
    let mut elem_lang: Option<String> = None;

    for attr in e.attributes().flatten() {
        if attr.value.len() > limits.max_attribute_length {
            continue;
        }
        match attr.key.as_ref() {
            "type" => {
                content_type = Some(normalize_atom_content_type(attr.value.as_ref()).into());
            }
            "src" => src = Some(attribute_value(&attr).into_owned()),
            "xml:lang" | "lang" => elem_lang = capped_lang(&attr).or(elem_lang),
            _ => {}
        }
    }

    // RFC 4287 §4.1.3.1: absent `type` defaults to "text".
    let content_type = content_type.or_else(|| Some(MimeType::TEXT_PLAIN.into()));

    let effective_lang = match &elem_lang {
        Some(l) if l.is_empty() => None,
        Some(l) => Some(l.as_str()),
        None => lang,
    };
    let effective_base = base_ctx.base().map(Url::from);

    src.map(|src_val| Content {
        value: String::new(),
        content_type,
        language: effective_lang.filter(|s| !s.is_empty()).map(Into::into),
        base: effective_base,
        src: Some(src_val.into()),
    })
}

/// Accumulated loop-local state for [`parse_atom_source`], moved into a struct to
/// keep the parse loop itself under the function-length budget.
#[derive(Default)]
struct SourceFields {
    title: Option<String>,
    link: Option<String>,
    first_link_href: Option<String>,
    id: Option<String>,
    links: Vec<Link>,
    updated: Option<Timestamp>,
    updated_str: Option<String>,
    rights: Option<String>,
    has_explicit_link: bool,
    author: Option<String>,
    title_base: Option<String>,
    rights_base: Option<String>,
}

impl SourceFields {
    /// Handle a `<link>` child element: parse its attributes and record it.
    ///
    /// `has_explicit_link` is only set inside the `Some(lnk)` branch — a `<link>`
    /// whose attributes fail to parse must not set it, since it feeds `guidislink`
    /// in [`SourceFields::finish`].
    fn push_link(
        &mut self,
        element: &BytesStart<'_>,
        limits: &ParserLimits,
        base: &BaseUrlContext,
    ) {
        if let Some(mut lnk) =
            Link::from_attributes(element.attributes().flatten(), limits.max_attribute_length)
        {
            if let Some(href) = base.resolve_reference(&lnk.href) {
                lnk.href = href.into();
            }
            // Track first alternate rel for link; fall back to first link seen.
            if lnk.rel.as_deref() == Some("alternate") && self.link.is_none() {
                self.link = Some(lnk.href.to_string());
            }
            if self.first_link_href.is_none() {
                self.first_link_href = Some(lnk.href.to_string());
            }
            self.has_explicit_link = true;
            self.links.try_push_limited(lnk, limits.max_links_per_entry);
        }
    }

    /// Resolve the link fallback and `guidislink`, then build the final [`Source`].
    fn finish(mut self, base: &BaseUrlContext) -> Source {
        // Fall back to first link of any rel if no alternate was found
        if self.link.is_none() {
            self.link = self.first_link_href;
        }

        // Compute guidislink per Python feedparser semantics:
        // - None when no <id> present
        // - Some(true) when <id> looks like a URL and no explicit <link> present
        // - Some(false) otherwise
        let guidislink = self.id.as_deref().map(|id_val| {
            let id_is_url = id_val.starts_with("http://")
                || id_val.starts_with("https://")
                || id_val.starts_with("ftp://");
            id_is_url && !self.has_explicit_link
        });

        // When guidislink is true, populate link from the id value (matching Python feedparser)
        if guidislink == Some(true) {
            self.link.clone_from(&self.id);
        }

        Source {
            title: self.title,
            href: None,
            link: self.link.map(Into::into),
            author: self.author,
            id: self.id,
            links: self.links,
            updated: self.updated,
            updated_str: self.updated_str,
            rights: self.rights,
            guidislink,
            base: base.base().map(Url::from),
        }
    }
}

/// Parse <source> element (renamed to avoid confusion with RSS source)
fn parse_atom_source(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: &mut usize,
    base: &BaseUrlContext,
    bases: &mut FieldBases<EntryField>,
) -> Result<Source> {
    let mut fields = SourceFields::default();

    loop {
        match reader.read_event_into(buf) {
            ref event if let Some((e, form)) = open_tag(event) => {
                *depth += 1;
                check_depth(*depth, limits.max_nesting_depth)?;

                let element = e.to_owned();
                let name = element.name();
                let namespace = classify(name.as_ref(), ATOM_NAMESPACES, reader);
                let element_base = scoped_base(base, &element, limits.max_attribute_length);
                match core_name(name.as_ref(), &namespace).as_bytes() {
                    b"title" if !form.is_empty() => {
                        let (text, value_base) =
                            read_source_prose(reader, buf, limits, &element, &element_base);
                        if !keeps_earlier_value(&text, fields.title.as_deref()) {
                            fields.title = Some(text);
                            fields.title_base = value_base;
                        }
                    }
                    b"link" => {
                        fields.push_link(&element, limits, &element_base);
                        if !form.is_empty() {
                            skip_to_end(reader, buf, b"link");
                        }
                    }
                    b"id" if !form.is_empty() => {
                        let text = read_text(reader, buf, limits);
                        if !text.is_empty() {
                            fields.id = Some(element_base.resolve_reference_or_keep(text));
                        }
                    }
                    b"updated" | b"modified" if !form.is_empty() => {
                        let text = read_text(reader, buf, limits);
                        set_date(&mut fields.updated, &mut fields.updated_str, text);
                    }
                    b"rights" if !form.is_empty() => {
                        let (text, value_base) =
                            read_source_prose(reader, buf, limits, &element, &element_base);
                        if !keeps_earlier_value(&text, fields.rights.as_deref()) {
                            fields.rights = Some(text);
                            fields.rights_base = value_base;
                        }
                    }
                    b"author" if !form.is_empty() => {
                        if let Ok((person, _)) =
                            parse_person(reader, buf, limits, depth, &element_base)
                        {
                            fields.author = person.flat_string().map(|s| s.to_string());
                        }
                    }
                    _ if !form.is_empty() => skip_element(reader, buf, limits, *depth)?,
                    _ => {}
                }
                *depth = depth.saturating_sub(1);
            }
            Event::End(e) if e.local_name().as_ref() == "source" => break,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    let title = fields.title.as_deref().unwrap_or_default();
    bases.set(EntryField::SourceTitle, title, fields.title_base.as_deref());
    let rights = fields.rights.as_deref().unwrap_or_default();
    bases.set(
        EntryField::SourceRights,
        rights,
        fields.rights_base.as_deref(),
    );

    Ok(fields.finish(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_prose_applies_the_xml_base_of_its_xhtml_wrapper() -> Result<()> {
        let div = r#"<div xml:base="http://own.org/"><a href="p">x</a></div>"#;
        let xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom" xml:base="http://root.org/">
            <entry><source xml:base="http://src.org/">
                <title type="xhtml" xml:base="http://title.org/">{div}</title>
                <rights type="xhtml"> {div} </rights>
            </source></entry>
            <entry><source xml:base="http://src.org/">
                <title type="xhtml">{div}<a href="p">y</a></title>
                <rights type="html">{div}</rights>
            </source></entry></feed>"#
        );
        let feed = crate::parse(xml.as_bytes())?;
        let hrefs = |entry: &Entry| {
            entry.source.as_ref().map(|source| {
                [&source.title, &source.rights].map(|value| {
                    let value = value.as_deref().unwrap_or_default();
                    value.contains(r#"href="http://own.org/p""#)
                })
            })
        };

        assert_eq!(hrefs(&feed.entries[0]), Some([true, true]));
        // Neither a `<div>` with a sibling nor one in an `html` value is a wrapper.
        assert_eq!(hrefs(&feed.entries[1]), Some([false, false]));
        Ok(())
    }

    #[test]
    fn only_the_uri_that_leaves_a_person_blank_counts_as_rejected() -> Result<()> {
        for (uris, rejected) in [
            ("<uri>http://e.com/a</uri><uri>javascript:x</uri>", 0),
            ("<uri>javascript:x</uri><uri>http://e.com/a</uri>", 0),
            ("<uri>javascript:x</uri>", "javascript:x".len()),
        ] {
            let xml = format!("<author>{uris}</author>");
            let mut reader = XmlReader::new(xml.as_bytes());
            let mut buf = Vec::new();
            super::super::common::advance_past_start(&mut reader, &mut buf);
            let limits = ParserLimits::default();
            let base = BaseUrlContext::new();
            let (_, counted) = parse_person(&mut reader, &mut buf, &limits, &mut 1, &base)?;
            assert_eq!(counted, rejected, "{uris}");
        }
        Ok(())
    }

    #[test]
    fn a_self_closing_source_author_does_not_swallow_the_next_element() -> Result<()> {
        let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom">
            <entry><source><author/><id>urn:s</id></source><id>urn:e</id></entry>
        </feed>"#;

        let feed = parse_atom10(xml)?;
        let entry = &feed.entries[0];
        let source = entry.source.as_ref();
        assert_eq!(source.and_then(|s| s.id.as_deref()), Some("urn:s"));
        assert_eq!(entry.id.as_deref(), Some("urn:e"));
        Ok(())
    }

    #[test]
    fn test_parse_basic_atom() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Example Feed</title>
            <link href="http://example.org/"/>
            <updated>2024-12-14T10:00:00Z</updated>
            <id>urn:uuid:60a76c80-d399-11d9-b93C-0003939e0af6</id>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Atom10);
        assert!(!feed.bozo);
        assert_eq!(feed.feed.title.as_deref(), Some("Example Feed"));
        assert_eq!(feed.feed.link.as_deref(), Some("http://example.org/"));
        assert!(feed.feed.updated.is_some());
    }

    #[test]
    fn test_parse_atom_with_entries() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <entry>
                <title>Entry 1</title>
                <link href="http://example.org/1"/>
                <id>entry1</id>
                <updated>2024-12-14T09:00:00Z</updated>
            </entry>
            <entry>
                <title>Entry 2</title>
                <id>entry2</id>
                <updated>2024-12-13T09:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries.len(), 2);
        assert_eq!(feed.entries[0].title.as_deref(), Some("Entry 1"));
        assert_eq!(feed.entries[0].id.as_deref(), Some("entry1"));
    }

    // Regression tests for #463: a malformed entity in a feed-level field must
    // not abort the whole parse — sibling <entry>s must still be recovered.

    #[test]
    fn test_feed_title_malformed_entity_recovers_entries() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Fish & Chips</title>
            <entry><title>Entry 1</title><id>entry1</id></entry>
            <entry><title>Entry 2</title><id>entry2</id></entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
        assert_eq!(feed.entries.len(), 2);
        assert_eq!(feed.entries[0].title.as_deref(), Some("Entry 1"));
        assert_eq!(feed.entries[1].title.as_deref(), Some("Entry 2"));
    }

    #[test]
    fn test_feed_category_malformed_entity_recovers_entries() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <category term="x">Fish & Chips</category>
            <entry><title>Entry 1</title><id>entry1</id></entry>
            <entry><title>Entry 2</title><id>entry2</id></entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
        assert_eq!(feed.entries.len(), 2);
    }

    #[test]
    fn test_entry_malformed_entity_does_not_leak_into_feed_fields() {
        // #463 S3: a malformed entity inside a normal <entry> (not an over-limit
        // one) must not leak that entry's own <title> into the feed-level fields —
        // the pre-existing defect the issue used entry-level recovery as the
        // reference-correct behavior for, but which was itself still broken via
        // this path.
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>REAL FEED TITLE</title>
            <entry><x><y><z/></y></x><title>ENTRY TITLE</title><id>entry1</id></entry>
            <entry><title>Entry Two OK</title><id>entry2</id></entry>
        </feed>"#;

        let limits = ParserLimits::default().with_max_nesting_depth(4);
        let feed = parse_atom10_with_limits(xml, limits).unwrap();
        assert!(feed.bozo);
        assert_eq!(feed.feed.title.as_deref(), Some("REAL FEED TITLE"));
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].title.as_deref(), Some("Entry Two OK"));
    }

    #[test]
    fn test_parse_atom_with_author() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <author>
                <name>John Doe</name>
                <email>john@example.com</email>
                <uri>http://example.com/~john</uri>
            </author>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.author.as_deref(),
            Some("John Doe (john@example.com)")
        );
        assert_eq!(feed.feed.authors.len(), 1);
        assert_eq!(
            feed.feed.authors[0].email.as_deref(),
            Some("john@example.com")
        );
    }

    #[test]
    fn test_parse_atom_text_types() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title type="text">Plain text</title>
            <subtitle type="html">&lt;b&gt;HTML&lt;/b&gt; content</subtitle>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().content_type,
            TextType::Text
        );
        assert_eq!(
            feed.feed.subtitle_detail.as_ref().unwrap().content_type,
            TextType::Html
        );
    }

    #[test]
    fn test_parse_atom_with_content() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <title>Test Entry</title>
                <id>test</id>
                <updated>2024-12-14T09:00:00Z</updated>
                <content type="html">&lt;p&gt;Content&lt;/p&gt;</content>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].content.len(), 1);
        assert!(feed.entries[0].content[0].value.contains("Content"));
    }

    #[test]
    fn test_parse_atom_with_categories() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <category term="technology" scheme="http://example.com/categories" label="Tech"/>
            <category term="news"/>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.tags.len(), 2);
        assert_eq!(feed.feed.tags[0].term, "technology");
        assert_eq!(feed.feed.tags[0].label.as_deref(), Some("Tech"));
    }

    #[test]
    fn test_parse_atom_with_generator() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <generator uri="http://example.com/" version="1.0">Example CMS</generator>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.feed.generator_detail.is_some());
        let generator_detail = feed.feed.generator_detail.as_ref().unwrap();
        assert_eq!(generator_detail.name, "Example CMS");
        assert_eq!(
            generator_detail.href.as_deref(),
            Some("http://example.com/")
        );
        assert_eq!(generator_detail.version.as_deref(), Some("1.0"));
    }

    #[test]
    fn test_parse_atom_with_icon_and_logo() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <icon>http://example.com/icon.png</icon>
            <logo>http://example.com/logo.png</logo>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.icon.as_deref(),
            Some("http://example.com/icon.png")
        );
        assert_eq!(
            feed.feed.logo.as_deref(),
            Some("http://example.com/logo.png")
        );
    }

    #[test]
    fn test_parse_atom_with_rights() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <rights type="html">&lt;p&gt;Copyright 2024&lt;/p&gt;</rights>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.feed.rights.is_some());
        assert!(feed.feed.rights_detail.is_some());
    }

    #[test]
    fn test_parse_atom_with_contributors() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <contributor>
                <name>Jane Doe</name>
                <email>jane@example.com</email>
            </contributor>
            <contributor>
                <name>Bob Smith</name>
            </contributor>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.contributors.len(), 2);
        assert_eq!(feed.feed.contributors[0].name.as_deref(), Some("Jane Doe"));
    }

    #[test]
    fn test_parse_atom_entry_with_summary() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <title>Entry</title>
                <id>test</id>
                <updated>2024-12-14T09:00:00Z</updated>
                <summary type="text">This is a summary</summary>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.entries[0].summary.as_deref(),
            Some("This is a summary")
        );
        assert!(feed.entries[0].summary_detail.is_some());
    }

    #[test]
    fn test_parse_atom_entry_with_published() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <title>Entry</title>
                <id>test</id>
                <updated>2024-12-14T09:00:00Z</updated>
                <published>2024-12-13T09:00:00Z</published>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.entries[0].published.is_some());
        assert!(feed.entries[0].updated.is_some());
    }

    #[test]
    fn test_parse_atom_entry_with_source() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <title>Entry</title>
                <id>test</id>
                <updated>2024-12-14T09:00:00Z</updated>
                <source>
                    <title>Source Feed</title>
                    <id>source-id</id>
                    <link href="http://source.example.com"/>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.entries[0].source.is_some());
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.title.as_deref(), Some("Source Feed"));
        assert_eq!(source.id.as_deref(), Some("source-id"));
    }

    #[test]
    fn test_parse_atom_source_link_before_id() {
        // Regression test for issue #174: skip_to_end on empty <link/> consumed
        // subsequent siblings including <id>, causing source.id to return None.
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <id>urn:test</id>
            <entry>
                <title>Entry</title>
                <id>urn:entry</id>
                <source>
                    <title>Source</title>
                    <link href="http://x.com/"/>
                    <id>source-id-here</id>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.id.as_deref(), Some("source-id-here"));
        assert_eq!(source.link.as_deref(), Some("http://x.com/"));
    }

    #[test]
    fn test_parse_atom_source_updated() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source Feed</title>
                    <id>urn:source</id>
                    <updated>2025-01-12T00:00:00Z</updated>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert!(source.updated.is_some());
        assert_eq!(source.updated_str.as_deref(), Some("2025-01-12T00:00:00Z"));
    }

    #[test]
    fn test_parse_atom_source_rights() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source Feed</title>
                    <rights>Copyright 2025</rights>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.rights.as_deref(), Some("Copyright 2025"));
    }

    #[test]
    fn test_parse_atom_source_links() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source</title>
                    <link href="http://a.com/" rel="alternate"/>
                    <link href="http://a.com/feed" rel="self"/>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.links.len(), 2);
        assert_eq!(source.link.as_deref(), Some("http://a.com/"));
    }

    #[test]
    fn test_parse_atom_source_guidislink_true() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source</title>
                    <id>http://example.com/feed</id>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.guidislink, Some(true));
        assert_eq!(source.link.as_deref(), Some("http://example.com/feed"));
    }

    #[test]
    fn test_parse_atom_source_guidislink_false_with_link() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source</title>
                    <id>http://example.com/feed</id>
                    <link href="http://other.com/"/>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.guidislink, Some(false));
        assert_eq!(source.link.as_deref(), Some("http://other.com/"));
    }

    #[test]
    fn test_parse_atom_source_guidislink_urn_id() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source</title>
                    <id>urn:uuid:60a76c80-d399-11d9</id>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.guidislink, Some(false));
        assert!(source.link.is_none());
    }

    #[test]
    fn test_parse_atom_source_no_id() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <id>e1</id>
                <source>
                    <title>Source</title>
                    <link href="http://a.com/"/>
                </source>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert!(source.guidislink.is_none());
        assert_eq!(source.link.as_deref(), Some("http://a.com/"));
    }

    #[test]
    fn test_parse_atom_multiple_links() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <link href="http://example.com/" rel="alternate"/>
            <link href="http://example.com/feed" rel="self"/>
            <link href="http://example.com/related" rel="related"/>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.links.len(), 3);
        assert_eq!(feed.feed.link.as_deref(), Some("http://example.com/"));
    }

    #[test]
    fn test_parse_atom_link_type_defaults() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <link href="http://example.com/" rel="alternate"/>
            <link href="http://example.com/feed" rel="self"/>
            <link href="http://hub.example.com/" rel="hub"/>
            <link href="http://example.com/audio.mp3" rel="enclosure"/>
            <link href="http://example.com/explicit" rel="alternate" type="application/xhtml+xml"/>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let links = &feed.feed.links;
        assert_eq!(links.len(), 5);

        let alternate = links
            .iter()
            .find(|l| l.rel.as_deref() == Some("alternate") && !l.href.contains("explicit"))
            .unwrap();
        assert_eq!(
            alternate.link_type.as_deref(),
            Some("text/html"),
            "alternate without type should default to text/html"
        );

        let self_link = links
            .iter()
            .find(|l| l.rel.as_deref() == Some("self"))
            .unwrap();
        assert_eq!(
            self_link.link_type.as_deref(),
            Some("application/atom+xml"),
            "self without type should default to application/atom+xml"
        );

        let hub = links
            .iter()
            .find(|l| l.rel.as_deref() == Some("hub"))
            .unwrap();
        assert_eq!(
            hub.link_type.as_deref(),
            Some("text/html"),
            "hub without type should default to text/html"
        );

        let enclosure = links
            .iter()
            .find(|l| l.rel.as_deref() == Some("enclosure"))
            .unwrap();
        assert_eq!(
            enclosure.link_type.as_deref(),
            Some("text/html"),
            "enclosure without type should default to text/html"
        );

        let explicit = links.iter().find(|l| l.href.contains("explicit")).unwrap();
        assert_eq!(
            explicit.link_type.as_deref(),
            Some("application/xhtml+xml"),
            "explicit type must be preserved"
        );
    }

    #[test]
    fn test_parse_atom_xhtml_content() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title type="xhtml">
                <div xmlns="http://www.w3.org/1999/xhtml">XHTML Title</div>
            </title>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let title_detail = feed.feed.title_detail.as_ref().unwrap();
        assert_eq!(title_detail.content_type, TextType::Xhtml);
        assert_eq!(title_detail.value, "XHTML Title");
    }

    #[test]
    fn test_parse_atom_with_limits_exceeded() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry><title>E1</title><id>1</id><updated>2024-01-01T00:00:00Z</updated></entry>
            <entry><title>E2</title><id>2</id><updated>2024-01-01T00:00:00Z</updated></entry>
            <entry><title>E3</title><id>3</id><updated>2024-01-01T00:00:00Z</updated></entry>
        </feed>"#;

        let limits = ParserLimits {
            max_entries: 2,
            ..Default::default()
        };
        let feed = parse_atom10_with_limits(xml, limits).unwrap();
        assert_eq!(feed.entries.len(), 2);
    }

    #[test]
    fn test_parse_atom_malformed_continues() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Valid Title</title>
            <invalid_tag>
                <nested>broken
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(feed.bozo);
        assert!(feed.feed.title.is_some());
    }

    #[test]
    fn test_parse_atom_empty_elements() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <link href="http://example.com/"/>
            <category term="test"/>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.links.len(), 1);
        assert_eq!(feed.feed.tags.len(), 1);
    }

    #[test]
    fn test_parse_atom_license_feed() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test Feed</title>
            <link rel="license" href="https://creativecommons.org/licenses/by/4.0/"/>
            <link rel="alternate" href="https://example.com/"/>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.license.as_deref(),
            Some("https://creativecommons.org/licenses/by/4.0/")
        );
        assert_eq!(feed.feed.link.as_deref(), Some("https://example.com/"));
    }

    #[test]
    fn test_parse_atom_license_entry() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <entry>
                <title>Licensed Entry</title>
                <id>urn:uuid:1</id>
                <link rel="license" href="https://creativecommons.org/licenses/by-sa/3.0/"/>
                <link rel="alternate" href="https://example.com/entry/1"/>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(
            feed.entries[0].license.as_deref(),
            Some("https://creativecommons.org/licenses/by-sa/3.0/")
        );
        assert_eq!(
            feed.entries[0].link.as_deref(),
            Some("https://example.com/entry/1")
        );
    }

    #[test]
    fn test_parse_atom_feed_next_url() {
        let xml = include_bytes!("../../../../tests/fixtures/atom-pagination.xml");
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.feed.next_url.as_deref(),
            Some("http://example.com/feed?page=2")
        );
    }

    #[test]
    fn test_parse_atom_feed_next_url_absent() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>No Pagination</title>
            <link href="http://example.com/" rel="alternate"/>
            <id>urn:uuid:no-pagination</id>
            <updated>2024-01-01T00:00:00Z</updated>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.next_url.is_none());
    }

    #[test]
    fn test_thr_count_and_updated_happy_path() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies"
                  thr:count="10" thr:updated="2024-01-15T12:00:00Z"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, Some(10));
        assert!(replies_link.thr_updated.is_some());
    }

    #[test]
    fn test_thr_count_zero() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies" thr:count="0"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, Some(0));
    }

    #[test]
    fn test_thr_count_whitespace_trimmed() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies"
                  thr:count=" 10 " thr:updated=" 2024-01-15T12:00:00Z "/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, Some(10));
        assert!(replies_link.thr_updated.is_some());
    }

    #[test]
    fn test_thr_attrs_missing_yields_none() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, None);
        assert!(replies_link.thr_updated.is_none());
    }

    #[test]
    fn test_thr_count_malformed_no_bozo() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies"
                  thr:count="abc" thr:updated="not-a-date"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo, "malformed thr: attrs must not set bozo");
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, None);
        assert!(replies_link.thr_updated.is_none());
    }

    #[test]
    fn test_thr_count_negative_no_bozo() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies" thr:count="-5"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, None);
    }

    #[test]
    fn test_thr_count_overflow_no_bozo() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="replies" href="http://example.com/replies"
                  thr:count="99999999999"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let replies_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("replies"))
            .expect("replies link");
        assert_eq!(replies_link.thr_count, None);
    }

    #[test]
    fn test_thr_count_on_non_replies_link() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:thr="http://purl.org/syndication/thread/1.0">
          <title>Test</title>
          <id>urn:uuid:test</id>
          <updated>2024-01-15T12:00:00Z</updated>
          <entry>
            <title>Post</title>
            <id>urn:uuid:entry-1</id>
            <updated>2024-01-15T12:00:00Z</updated>
            <link rel="alternate" href="http://example.com/post" thr:count="5"/>
          </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let alt_link = feed.entries[0]
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("alternate"))
            .expect("alternate link");
        assert_eq!(alt_link.thr_count, Some(5));
    }

    #[test]
    fn test_parse_entry_rights() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <entry>
                <title>Entry with rights</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <rights>Copyright 2024 Example Corp</rights>
            </entry>
            <entry>
                <title>Entry without rights</title>
                <id>entry2</id>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.entries[0].rights.as_deref(),
            Some("Copyright 2024 Example Corp")
        );
        assert!(feed.entries[0].rights_detail.is_some());
        assert!(feed.entries[1].rights.is_none());
    }

    #[test]
    fn test_parse_atom_xml_lang_feed_language() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom" xml:lang="de">
            <title>German Example</title>
            <subtitle>Subtitle</subtitle>
            <rights>All rights reserved</rights>
            <id>urn:test:lang-feed</id>
            <updated>2024-01-01T00:00:00Z</updated>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.language.as_deref(), Some("de"));
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            feed.feed
                .subtitle_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("de")
        );
        assert_eq!(
            feed.feed
                .rights_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("de")
        );
    }

    #[test]
    fn test_parse_atom_xml_lang_entry_inherits_feed() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom" xml:lang="de">
            <title>Feed</title>
            <id>urn:test</id>
            <updated>2024-01-01T00:00:00Z</updated>
            <entry>
                <title>Entry inheriting feed lang</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <summary>Summary</summary>
                <content>Body</content>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("de")
        );
        assert_eq!(
            feed.entries[0]
                .summary_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("de")
        );
        assert_eq!(feed.entries[0].content[0].language.as_deref(), Some("de"));
    }

    #[test]
    fn test_parse_atom_xml_lang_entry_overrides_feed() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom" xml:lang="de">
            <title>Feed</title>
            <id>urn:test</id>
            <updated>2024-01-01T00:00:00Z</updated>
            <entry xml:lang="fr">
                <title>Entry in French</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <summary>Summary in French</summary>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.language.as_deref(), Some("de"));
        assert_eq!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("fr")
        );
        assert_eq!(
            feed.entries[0]
                .summary_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("fr")
        );
    }

    #[test]
    fn test_parse_atom_xml_lang_no_language() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>No Language</title>
            <id>urn:test</id>
            <updated>2024-01-01T00:00:00Z</updated>
            <entry>
                <title>Entry</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.language.is_none());
        assert!(feed.feed.title_detail.as_ref().unwrap().language.is_none());
        assert!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .is_none()
        );
    }

    #[test]
    fn test_parse_atom_xml_lang_invalid_tag_passthrough() {
        // Invalid BCP 47 values must be stored as-is (bozo pattern: no validation).
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom" xml:lang="not-a-real-lang">
            <title>Test</title>
            <id>urn:test</id>
            <updated>2024-01-01T00:00:00Z</updated>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.feed.language.as_deref(), Some("not-a-real-lang"));
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().language.as_deref(),
            Some("not-a-real-lang")
        );
    }

    #[test]
    fn test_parse_atom03_xml_lang() {
        // Atom 0.3 uses the same code path — xml:lang should propagate identically.
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://purl.org/atom/ns#" xml:lang="ja">
            <title>Japanese Feed</title>
            <id>urn:test:atom03</id>
            <modified>2024-01-01T00:00:00Z</modified>
            <entry>
                <title>Article</title>
                <id>entry1</id>
                <modified>2024-01-01T00:00:00Z</modified>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Atom03);
        assert_eq!(feed.feed.language.as_deref(), Some("ja"));
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().language.as_deref(),
            Some("ja")
        );
        assert_eq!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("ja")
        );
    }

    #[test]
    fn test_atom_content_fallback_to_summary() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<entry><title>E</title><id>u2</id><updated>2026-01-01T00:00:00Z</updated>
  <content type="html">&lt;p&gt;Content only&lt;/p&gt;</content></entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.entries[0].summary.as_deref(),
            Some("<p>Content only</p>")
        );
    }

    #[test]
    fn test_atom_namespaces_default_and_prefixed() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom"
      xmlns:dc="http://purl.org/dc/elements/1.1/">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.namespaces.get("").map(String::as_str),
            Some("http://www.w3.org/2005/Atom")
        );
        assert_eq!(
            feed.namespaces.get("dc").map(String::as_str),
            Some("http://purl.org/dc/elements/1.1/")
        );
    }

    #[test]
    fn test_atom_no_namespaces() {
        let xml = br#"<?xml version="1.0"?>
<feed><title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated></feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(feed.namespaces.is_empty());
    }

    #[test]
    fn test_atom03_detected_via_namespaces() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://purl.org/atom/ns#">
<title>T</title><id>u</id><modified>2004-01-01T00:00:00Z</modified>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.version, crate::types::FeedVersion::Atom03);
        assert_eq!(
            feed.namespaces.get("").map(String::as_str),
            Some("http://purl.org/atom/ns#")
        );
    }

    #[test]
    fn test_atom_itunes_feed_metadata() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Podcast Feed</title>
            <itunes:author>Jane Doe</itunes:author>
            <itunes:subtitle>A great show</itunes:subtitle>
            <itunes:summary>Long description</itunes:summary>
            <itunes:explicit>yes</itunes:explicit>
            <itunes:image href="https://example.com/cover.jpg"/>
            <itunes:type>serial</itunes:type>
            <itunes:complete>Yes</itunes:complete>
            <itunes:new-feed-url>https://example.com/new.xml</itunes:new-feed-url>
            <itunes:block>yes</itunes:block>
            <itunes:keywords>tech, rust</itunes:keywords>
            <itunes:category text="Technology">
                <itunes:category text="Software"/>
            </itunes:category>
            <itunes:owner>
                <itunes:name>Owner Name</itunes:name>
                <itunes:email>owner@example.com</itunes:email>
            </itunes:owner>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let itunes = feed.feed.itunes.as_ref().unwrap();
        assert_eq!(itunes.author.as_deref(), Some("Jane Doe"));
        assert_eq!(itunes.subtitle.as_deref(), Some("A great show"));
        assert_eq!(itunes.summary.as_deref(), Some("Long description"));
        assert_eq!(itunes.explicit, Some(true));
        assert_eq!(
            itunes.image.as_deref(),
            Some("https://example.com/cover.jpg")
        );
        assert_eq!(
            feed.feed.image.as_ref().map(|i| i.url.as_str()),
            Some("https://example.com/cover.jpg")
        );
        assert_eq!(itunes.podcast_type.as_deref(), Some("serial"));
        assert_eq!(itunes.complete.as_deref(), Some("Yes"));
        assert_eq!(
            itunes.new_feed_url.as_deref(),
            Some("https://example.com/new.xml")
        );
        assert_eq!(itunes.block, Some(1));
        assert_eq!(itunes.keywords, vec!["tech", "rust"]);
        assert_eq!(itunes.categories.len(), 1);
        assert_eq!(itunes.categories[0].text, "Technology");
        assert_eq!(
            itunes.categories[0].subcategory.as_deref(),
            Some("Software")
        );
        let owner = itunes.owner.as_ref().unwrap();
        assert_eq!(owner.name.as_deref(), Some("Owner Name"));
        assert_eq!(owner.email.as_deref(), Some("owner@example.com"));
        // #631: itunes:owner name wins over itunes:author, as in RSS 2.0
        assert_eq!(feed.feed.author.as_deref(), Some("Owner Name"));
    }

    #[test]
    fn test_atom_itunes_entry_metadata() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Podcast</title>
            <entry>
                <id>ep1</id>
                <title>Episode One</title>
                <itunes:title>iTunes Title</itunes:title>
                <itunes:author>Episode Author</itunes:author>
                <itunes:duration>1:23:45</itunes:duration>
                <itunes:explicit>yes</itunes:explicit>
                <itunes:image href="https://example.com/ep.jpg"/>
                <itunes:episode>5</itunes:episode>
                <itunes:season>2</itunes:season>
                <itunes:episodeType>full</itunes:episodeType>
                <itunes:subtitle>Ep subtitle</itunes:subtitle>
                <itunes:summary>Ep summary</itunes:summary>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let itunes = feed.entries[0].itunes.as_ref().unwrap();
        assert_eq!(itunes.title.as_deref(), Some("iTunes Title"));
        assert_eq!(itunes.author.as_deref(), Some("Episode Author"));
        assert_eq!(itunes.duration.as_deref(), Some("1:23:45"));
        assert_eq!(itunes.explicit, Some(true));
        assert_eq!(itunes.image.as_deref(), Some("https://example.com/ep.jpg"));
        assert_eq!(itunes.episode.as_deref(), Some("5"));
        assert_eq!(itunes.season.as_deref(), Some("2"));
        assert_eq!(itunes.episode_type.as_deref(), Some("full"));
        assert_eq!(itunes.subtitle.as_deref(), Some("Ep subtitle"));
        assert_eq!(itunes.summary.as_deref(), Some("Ep summary"));
    }

    #[test]
    fn test_atom_itunes_explicit_no_returns_none() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>P</title>
            <itunes:explicit>no</itunes:explicit>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        let itunes = feed.feed.itunes.as_ref().unwrap();
        assert_eq!(itunes.explicit, None);
    }

    // Regression tests for fixes #262, #252, #251

    #[test]
    fn test_atom_source_link_field_populated() {
        // Fix #262: Atom <source><link href="..."/> should populate source.link, not source.href
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<entry><title>E</title><id>e1</id><updated>2026-01-01T00:00:00Z</updated>
  <source>
    <title>Origin</title>
    <id>urn:source</id>
    <link href="http://origin.example.com/"/>
  </source>
</entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.link.as_deref(), Some("http://origin.example.com/"));
        assert!(source.href.is_none(), "href must be None for Atom sources");
    }

    #[test]
    fn test_atom_source_author_field() {
        // Fix #262: Atom <source><author> should populate source.author
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<entry><title>E</title><id>e1</id><updated>2026-01-01T00:00:00Z</updated>
  <source>
    <title>Origin</title>
    <author><name>Alice</name><email>alice@example.com</email></author>
  </source>
</entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        let source = feed.entries[0].source.as_ref().unwrap();
        assert_eq!(source.author.as_deref(), Some("Alice (alice@example.com)"));
    }

    #[test]
    fn test_atom_content_src_attribute() {
        // Fix #252: <content src="..."> should parse out-of-line content
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<entry><title>E</title><id>e1</id><updated>2026-01-01T00:00:00Z</updated>
  <content type="image/png" src="http://example.com/image.png"/>
</entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.entries[0].content.is_empty());
        let content = &feed.entries[0].content[0];
        assert_eq!(content.src.as_deref(), Some("http://example.com/image.png"));
        assert_eq!(content.value, "");
        assert_eq!(content.content_type.as_deref(), Some("image/png"));
    }

    #[test]
    fn test_atom_author_flat_string_with_email() {
        // Fix #251: flat author string should be "Name (email)" when email is present
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<author><name>Bob</name><email>bob@example.com</email></author>
<entry><title>E</title><id>e1</id><updated>2026-01-01T00:00:00Z</updated>
  <author><name>Carol</name><email>carol@example.com</email></author>
</entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.author.as_deref(), Some("Bob (bob@example.com)"));
        assert_eq!(
            feed.entries[0].author.as_deref(),
            Some("Carol (carol@example.com)")
        );
    }

    #[test]
    fn test_atom_author_flat_string_name_only() {
        // Fix #251: when no email, flat string is just the name (no regression)
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<title>T</title><id>u</id><updated>2026-01-01T00:00:00Z</updated>
<entry><title>E</title><id>e1</id><updated>2026-01-01T00:00:00Z</updated>
  <author><name>Dave</name></author>
</entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].author.as_deref(), Some("Dave"));
    }

    #[test]
    fn test_atom_entry_guidislink_true_when_id_promoted_to_link() {
        // #285: when id is promoted to link, guidislink must be Some(true)
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <entry>
                <title>Entry</title>
                <id>http://example.com/1234</id>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].guidislink, Some(true));
        assert_eq!(
            feed.entries[0].link.as_deref(),
            Some("http://example.com/1234")
        );
    }

    #[test]
    fn test_atom_entry_guidislink_false_when_explicit_link_present() {
        // #285: when explicit <link> is present, guidislink must be Some(false)
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <entry>
                <title>Entry</title>
                <id>urn:uuid:1234</id>
                <link href="https://example.com/entry"/>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].guidislink, Some(false));
        assert_eq!(
            feed.entries[0].link.as_deref(),
            Some("https://example.com/entry")
        );
    }

    #[test]
    fn test_atom_entry_guidislink_is_none_when_no_id() {
        // Atom entries without <id> must have guidislink=None
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <entry>
                <title>Entry without id</title>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].guidislink, None);
    }

    #[test]
    fn test_atom_entry_dc_creator_fallback_author() {
        // #278: dc:creator must be used as fallback for entry.author
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:dc="http://purl.org/dc/elements/1.1/">
            <title>Test</title>
            <entry>
                <title>Entry</title>
                <id>urn:uuid:1234</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <dc:creator>Jane Doe</dc:creator>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].author.as_deref(), Some("Jane Doe"));
    }

    #[test]
    fn test_atom_entry_author_takes_precedence_over_dc_creator() {
        // #278: explicit <author> must take precedence over dc:creator
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:dc="http://purl.org/dc/elements/1.1/">
            <title>Test</title>
            <entry>
                <title>Entry</title>
                <id>urn:uuid:1234</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <author><name>John Smith</name></author>
                <dc:creator>Jane Doe</dc:creator>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.entries[0].author.as_deref(), Some("John Smith"));
    }

    // =========================================================================
    // Regression tests for #257, #281 (Atom-specific)
    // =========================================================================

    // TC-281-3: Atom itunes:complete 'Yes' returns raw string
    #[test]
    fn test_tc_281_3_atom_itunes_complete_raw_string() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>P</title>
            <itunes:complete>Yes</itunes:complete>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.itunes.as_ref().unwrap().complete.as_deref(),
            Some("Yes")
        );
    }

    // TC-257-9: Atom entry itunes:subtitle promotes to entry.subtitle
    #[test]
    fn test_tc_257_9_atom_entry_itunes_subtitle_promotes() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <entry>
                <title>E</title>
                <id>urn:test:1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <itunes:subtitle>Atom episode subtitle</itunes:subtitle>
            </entry>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        let entry = &feed.entries[0];
        assert_eq!(entry.subtitle.as_deref(), Some("Atom episode subtitle"));
        assert_eq!(
            entry.itunes.as_ref().unwrap().subtitle.as_deref(),
            Some("Atom episode subtitle")
        );
    }

    // TC-257-10: Atom feed: itunes:subtitle overrides <subtitle> regardless of order
    #[test]
    fn test_tc_257_10_atom_itunes_subtitle_overrides_subtitle() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <subtitle>Atom subtitle</subtitle>
            <itunes:subtitle>iTunes subtitle</itunes:subtitle>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.subtitle.as_deref(),
            Some("iTunes subtitle"),
            "Post-processing must override standard <subtitle> with itunes:subtitle"
        );
    }

    // TC-257-11: Atom feed: itunes:subtitle before <subtitle> — post-processing still wins
    #[test]
    fn test_tc_257_11_atom_itunes_subtitle_before_subtitle_post_processing_wins() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <itunes:subtitle>iTunes subtitle</itunes:subtitle>
            <subtitle>Atom subtitle</subtitle>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.subtitle.as_deref(),
            Some("iTunes subtitle"),
            "Reversed order — post-processing guarantees iTunes wins"
        );
    }

    // TC-257: Atom itunes:summary populates feed.summary
    #[test]
    fn test_tc_257_atom_itunes_summary_populates_feed_summary() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <subtitle>Atom subtitle</subtitle>
            <itunes:summary>Podcast summary</itunes:summary>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.summary.as_deref(), Some("Podcast summary"));
        assert_eq!(feed.feed.subtitle.as_deref(), Some("Atom subtitle"));
    }

    // TC-257-12A: Atom — empty itunes:subtitle does NOT override valid <subtitle>
    #[test]
    fn test_tc_257_12a_atom_empty_itunes_subtitle_no_override() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <subtitle>Valid Atom subtitle</subtitle>
            <itunes:subtitle></itunes:subtitle>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.subtitle.as_deref(),
            Some("Valid Atom subtitle"),
            "Empty itunes:subtitle must not override valid Atom <subtitle>"
        );
    }

    // Bug #301: Atom 0.3 <created> element maps to entry.created / entry.created_str
    #[test]
    fn test_atom03_created_element() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://purl.org/atom/ns#">
            <title>Test</title>
            <modified>2025-01-01T00:00:00Z</modified>
            <entry>
                <title>Entry</title>
                <id>urn:test:1</id>
                <issued>2024-12-01T00:00:00Z</issued>
                <modified>2024-12-02T00:00:00Z</modified>
                <created>2024-11-30T00:00:00Z</created>
            </entry>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        let entry = &feed.entries[0];
        assert!(
            entry.created.is_some(),
            "entry.created must be set from <created>"
        );
        assert_eq!(
            entry.created_str.as_deref(),
            Some("2024-11-30T00:00:00Z"),
            "entry.created_str must preserve raw date string"
        );
        // 2024-11-30 00:00:00 UTC
        assert_eq!(entry.created.unwrap().as_second(), 1_732_924_800);
    }

    // TC-257-12B: Atom — itunes:subtitle only present (no <subtitle>) sets feed.subtitle
    #[test]
    fn test_tc_257_12b_atom_itunes_subtitle_only_no_regression() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Feed</title>
            <itunes:subtitle>Only iTunes subtitle</itunes:subtitle>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(
            feed.feed.subtitle.as_deref(),
            Some("Only iTunes subtitle"),
            "itunes:subtitle must set feed.subtitle when no native <subtitle> present"
        );
    }

    #[test]
    fn test_atom03_tagline_maps_to_subtitle() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://purl.org/atom/ns#" version="0.3">
            <title>Test Feed</title>
            <tagline>My tagline</tagline>
            <modified>2004-01-01T00:00:00Z</modified>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Atom03);
        assert_eq!(feed.feed.subtitle.as_deref(), Some("My tagline"));
    }

    #[test]
    fn test_atom03_copyright_maps_to_rights() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://purl.org/atom/ns#" version="0.3">
            <title>Test Feed</title>
            <copyright>CC BY 4.0</copyright>
            <modified>2004-01-01T00:00:00Z</modified>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.version, FeedVersion::Atom03);
        assert_eq!(feed.feed.rights.as_deref(), Some("CC BY 4.0"));
    }

    #[test]
    fn test_atom_itunes_category_maps_to_tags() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom"
              xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <title>Podcast Feed</title>
            <itunes:category text="Technology">
                <itunes:category text="Software How-To"/>
            </itunes:category>
        </feed>"#;
        let feed = parse_atom10(xml).unwrap();
        let tech_tag = feed
            .feed
            .tags
            .iter()
            .find(|t| t.term == "Technology")
            .expect("Technology category must appear in tags");
        assert_eq!(
            tech_tag.scheme.as_deref(),
            Some("http://www.itunes.com/"),
            "itunes:category scheme must be http://www.itunes.com/"
        );
        assert!(
            tech_tag.label.is_none(),
            "itunes:category label must be None"
        );
        let sub_tag = feed
            .feed
            .tags
            .iter()
            .find(|t| t.term == "Software How-To")
            .expect("Software How-To subcategory must appear in tags");
        assert_eq!(sub_tag.scheme.as_deref(), Some("http://www.itunes.com/"));
        assert!(sub_tag.label.is_none());
        let itunes = feed.feed.itunes.as_ref().unwrap();
        assert_eq!(itunes.categories[0].text, "Technology");
        assert_eq!(
            itunes.categories[0].subcategory.as_deref(),
            Some("Software How-To")
        );
    }

    #[test]
    fn test_atom_base_propagates_to_text_constructs() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:base="http://example.com/" xml:lang="en">
  <title>Test Feed</title>
  <entry>
    <id>1</id>
    <title>Entry Title</title>
    <summary>Entry Summary</summary>
    <updated>2024-01-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.title_detail.as_ref().unwrap().language.as_deref(),
            Some("en")
        );
        assert_eq!(
            entry.title_detail.as_ref().unwrap().base.as_deref(),
            Some("http://example.com/")
        );
        assert_eq!(
            entry.summary_detail.as_ref().unwrap().language.as_deref(),
            Some("en")
        );
        assert_eq!(
            entry.summary_detail.as_ref().unwrap().base.as_deref(),
            Some("http://example.com/")
        );
    }

    #[test]
    fn test_atom_entry_level_lang_overrides_feed_lang() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="en">
  <title>Feed</title>
  <entry xml:lang="fr">
    <id>1</id>
    <title>Titre</title>
    <updated>2024-01-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("fr")
        );
    }

    #[test]
    fn test_atom_feed_level_lang_on_title() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="de" xml:base="http://example.com/">
  <title>Feed Titel</title>
  <subtitle>Untertitel</subtitle>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().language.as_deref(),
            Some("de")
        );
        assert_eq!(
            feed.feed.title_detail.as_ref().unwrap().base.as_deref(),
            Some("http://example.com/")
        );
    }

    #[test]
    fn test_atom_no_lang_yields_none() {
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>No Lang Feed</title>
  <entry>
    <id>1</id>
    <title>Entry</title>
    <updated>2024-01-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert!(feed.feed.title_detail.as_ref().unwrap().language.is_none());
        assert!(feed.feed.title_detail.as_ref().unwrap().base.is_none());
        assert!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .is_none()
        );
    }

    #[test]
    fn test_atom_element_level_empty_lang_clears_inherited() {
        // xml:lang="" on a text construct clears the parent-inherited language (XML spec).
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="en">
  <title xml:lang="">Cleared Lang Title</title>
  <entry>
    <id>1</id>
    <title xml:lang="">Cleared Entry Title</title>
    <summary>Inherited Summary</summary>
    <updated>2024-01-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        // Element-level xml:lang="" must clear the inherited "en"
        assert!(
            feed.feed.title_detail.as_ref().unwrap().language.is_none(),
            "feed title with xml:lang=\"\" should have None language"
        );
        assert!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .is_none(),
            "entry title with xml:lang=\"\" should have None language"
        );
        // summary has no xml:lang override -> inherits feed-level "en"
        assert_eq!(
            feed.entries[0]
                .summary_detail
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("en"),
            "entry summary without xml:lang override should inherit feed lang"
        );
    }

    #[test]
    fn test_atom_entry_level_empty_lang_clears_inherited() {
        // xml:lang="" on <entry> clears feed-level inherited lang for all its children.
        let xml = br#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="de">
  <title>Feed</title>
  <entry xml:lang="">
    <id>1</id>
    <title>Entry</title>
    <updated>2024-01-01T00:00:00Z</updated>
  </entry>
</feed>"#;
        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        // Entry with xml:lang="" should not inherit "de" from feed
        assert!(
            feed.entries[0]
                .title_detail
                .as_ref()
                .unwrap()
                .language
                .is_none(),
            "entry title under xml:lang=\"\" entry should have None language"
        );
    }

    #[test]
    fn test_atom_author_inheritance_from_feed() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <author><name>Feed Author</name><email>feed@example.com</email></author>
            <entry>
                <title>Entry without author</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].authors.len(), 1);
        assert_eq!(
            feed.entries[0].authors[0].name.as_deref(),
            Some("Feed Author")
        );
        // author is flat_string() which may include email
        assert!(
            feed.entries[0]
                .author
                .as_deref()
                .unwrap_or("")
                .contains("Feed Author")
        );
    }

    #[test]
    fn test_atom_entry_author_takes_precedence() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <author><name>Feed Author</name></author>
            <entry>
                <title>Entry with own author</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <author><name>Entry Author</name></author>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.entries[0].authors.len(), 1);
        assert_eq!(
            feed.entries[0].authors[0].name.as_deref(),
            Some("Entry Author")
        );
        assert_eq!(feed.entries[0].author.as_deref(), Some("Entry Author"));
    }

    #[test]
    fn test_atom_author_inheritance_mixed_entries() {
        let xml = br#"<?xml version="1.0"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Test</title>
            <author><name>Feed Author</name></author>
            <entry>
                <title>Entry with own author</title>
                <id>entry1</id>
                <updated>2024-01-01T00:00:00Z</updated>
                <author><name>Entry Author</name></author>
            </entry>
            <entry>
                <title>Entry without author</title>
                <id>entry2</id>
                <updated>2024-01-02T00:00:00Z</updated>
            </entry>
        </feed>"#;

        let feed = parse_atom10(xml).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.entries[0].author.as_deref(), Some("Entry Author"));
        assert_eq!(feed.entries[1].author.as_deref(), Some("Feed Author"));
    }

    #[test]
    fn test_atom_null_bytes_stripped_from_title() {
        let xml = b"<?xml version=\"1.0\"?>\
        <feed xmlns=\"http://www.w3.org/2005/Atom\">\
            <title>Hello\x00World</title>\
            <entry>\
                <title>Entry\x00Title</title>\
                <id>e1</id>\
                <updated>2024-01-01T00:00:00Z</updated>\
            </entry>\
        </feed>";

        let feed = parse_atom10(xml).unwrap();
        assert_eq!(feed.feed.title.as_deref(), Some("HelloWorld"));
        assert_eq!(feed.entries[0].title.as_deref(), Some("EntryTitle"));
    }

    #[test]
    fn test_admit_feed_entry_breaks_on_both_over_limit_paths() {
        use super::super::common::advance_past_start;
        let cases: [(&[u8], usize); 2] = [
            (b"<f><entry><a/></entry><s/></f>", 100),
            (b"<f><entry><a><b/></a></entry></f>", 3),
        ];
        let base = BaseUrlContext::new();
        for (xml, max_depth) in cases {
            let limits = ParserLimits::default()
                .with_max_entries(0)
                .with_max_nesting_depth(max_depth);
            let mut reader = XmlReader::new(xml);
            let mut buf = Vec::new();
            advance_past_start(&mut reader, &mut buf);
            advance_past_start(&mut reader, &mut buf);
            let mut ctx = FeedCtx {
                xml: XmlCtx {
                    reader: &mut reader,
                    buf: &mut buf,
                    limits: &limits,
                },
                base: &base,
                lang: None,
                rejected_author_url_bytes: &mut 0,
            };
            let mut feed = ParsedFeed::new();
            assert!(
                admit_feed_entry(&mut ctx, b"entry", &mut feed, 3, ElementForm::Start).is_break()
            );
        }
    }
}
