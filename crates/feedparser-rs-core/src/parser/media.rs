//! Media RSS namespace handling shared by the RSS 2.0 and Atom parsers.
//!
//! Item/entry-level objects, metadata and text, `media:group` and `media:content`
//! children, and the channel/feed-level elements live here once.

use quick_xml::events::{BytesStart, Event};

use super::{
    common::{
        ElementForm, LimitedCollectionExt, build_media_content, build_media_thumbnail, check_depth,
        collect_attributes, find_attribute, guessed_construct, in_element_scope, keywords,
        push_tag, read_item_text, read_prose, read_text, skip_element,
    },
    context::{EntryCtx, XmlCtx, XmlReader},
    item_ns::{ElementNamespace, classify},
};
use crate::{
    ParserLimits,
    error::Result,
    namespace::media_rss,
    types::{
        Entry, EntryField, FeedMeta, MediaCopyright, MediaCredit, Tag, TextConstruct, TextType,
        TypeOrigin, Url,
    },
};

/// Parse one `media:*` element at item (RSS) or entry (Atom) level.
pub(super) fn parse_item_media(
    ctx: &mut EntryCtx,
    media_element: &str,
    attrs: &[(Vec<u8>, String)],
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<()> {
    if parse_item_media_object(ctx, media_element, attrs, entry, depth, form)? {
        return Ok(());
    }
    if parse_item_media_meta(ctx, media_element, attrs, entry, form) {
        return Ok(());
    }
    parse_item_media_text(ctx, media_element, attrs, entry, form);
    Ok(())
}

/// Parse structured `media:*` elements that contain their own child content:
/// thumbnail, content, group.
///
/// Every arm returns `Ok(true)` unconditionally; `form` is only tested inside
/// arm bodies, so a self-closing structured element never falls through to the
/// text handlers.
fn parse_item_media_object(
    ctx: &mut EntryCtx,
    media_element: &str,
    attrs: &[(Vec<u8>, String)],
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    match media_element {
        "thumbnail" => {
            if let Some(thumb) = build_media_thumbnail(attrs, ctx.xml.limits) {
                entry
                    .media_thumbnail
                    .try_push_limited(thumb, ctx.xml.limits.max_enclosures);
            }
            if !form.is_empty() {
                skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
            }
            Ok(true)
        }
        "content" => {
            if let Some(content) = build_media_content(attrs, ctx.xml.limits) {
                entry
                    .media_content
                    .try_push_limited(content, ctx.xml.limits.max_enclosures);
            }
            if !form.is_empty() {
                parse_media_content_children(ctx, entry, depth)?;
            }
            Ok(true)
        }
        "group" => {
            // media:group is a transparent container; parse its children as if they
            // were direct siblings of the enclosing item.
            if !form.is_empty() {
                parse_media_group(ctx, entry, depth)?;
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Parse `media:*` metadata elements: rating, credit, copyright.
///
/// Every arm returns `Ok(true)` unconditionally; `form` is only tested inside
/// arm bodies (see [`parse_item_media_object`]).
fn parse_item_media_meta(
    ctx: &mut EntryCtx,
    media_element: &str,
    attrs: &[(Vec<u8>, String)],
    entry: &mut Entry,
    form: ElementForm,
) -> bool {
    match media_element {
        "rating" => {
            if !form.is_empty() {
                let scheme = find_attribute(attrs, b"scheme").map(str::to_owned);
                let text = read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
                media_rss::handle_entry_rating(scheme.as_deref(), &text, entry);
            }
            true
        }
        "credit" => {
            let role = find_attribute(attrs, b"role").map(str::to_owned);
            let scheme = find_attribute(attrs, b"scheme").map(str::to_owned);
            let text = if form.is_empty() {
                String::new()
            } else {
                read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits)
            };
            if !text.is_empty() {
                entry.media_credit.try_push_limited(
                    MediaCredit {
                        role,
                        scheme,
                        content: text,
                    },
                    ctx.xml.limits.max_links_per_entry,
                );
            }
            true
        }
        "copyright" => {
            let url = find_attribute(attrs, b"url").map(Url::from);
            if !form.is_empty() {
                read_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits);
            }
            let kept = entry.media_copyright.as_ref().and_then(|c| c.url.as_ref());
            if url.clone().unwrap_or_default().may_replace(kept) {
                entry.media_copyright = Some(MediaCopyright { url });
            }
            true
        }
        _ => false,
    }
}

/// Parse `media:*` text elements: description, title; falls back to the generic
/// Media RSS element handler for anything else.
fn parse_item_media_text(
    ctx: &mut EntryCtx,
    media_element: &str,
    attrs: &[(Vec<u8>, String)],
    entry: &mut Entry,
    form: ElementForm,
) {
    let base = ctx.base.base();
    match media_element {
        "description" => {
            let (text, is_plain) = read_media_text(&mut ctx.xml, attrs, form);
            if is_plain && !text.is_empty() {
                entry.bases.set(EntryField::MediaDescription, &text, base);
            }
            store_media_text(
                text,
                is_plain,
                base,
                &mut entry.media_description,
                (&mut entry.summary, &mut entry.summary_detail),
            );
        }
        "title" => {
            let (text, is_plain) = read_media_text(&mut ctx.xml, attrs, form);
            if is_plain && !text.is_empty() {
                entry.bases.set(EntryField::MediaTitle, &text, base);
            }
            let fallback = (&mut entry.title, &mut entry.title_detail);
            store_media_text(text, is_plain, base, &mut entry.media_title, fallback);
        }
        _ => {
            let media_elem = media_element.to_string();
            let text = read_item_text(&mut ctx.xml, form);
            media_rss::handle_entry_element(&media_elem, &text, entry, ctx.xml.limits);
        }
    }
}

/// Reads a `media:title` or `media:description` and whether its `type` is plain text.
fn read_media_text(
    xml: &mut XmlCtx,
    attrs: &[(Vec<u8>, String)],
    form: ElementForm,
) -> (String, bool) {
    let is_plain = find_attribute(attrs, b"type").is_none_or(|t| t == "plain");
    let text = if form.is_empty() {
        String::new()
    } else {
        read_prose(xml.reader, xml.buf, xml.limits).into_string()
    };
    (text, is_plain)
}

/// Stores non-empty media text in its own field when plain, and in the native `fallback`
/// field when that is still blank.
fn store_media_text(
    text: String,
    is_plain: bool,
    base: Option<&str>,
    own: &mut Option<String>,
    (fallback, fallback_detail): (&mut Option<String>, &mut Option<TextConstruct>),
) {
    if text.is_empty() {
        return;
    }
    if fallback.as_deref().is_none_or(str::is_empty) {
        let mut detail = guessed_construct(text.clone(), base);
        if !is_plain {
            detail.content_type = TextType::Html;
            detail.origin = TypeOrigin::Declared;
        }
        *fallback = Some(detail.value.clone());
        *fallback_detail = Some(detail);
    }
    if is_plain {
        *own = Some(text);
    }
}

/// Parse children of `<media:group>`, treating the group as a transparent container.
///
/// Per the Media RSS spec, `<media:group>` groups related media objects but has no
/// semantic meaning of its own; its children are promoted to the parent item level.
fn parse_media_group(ctx: &mut EntryCtx, entry: &mut Entry, depth: usize) -> Result<()> {
    let mut inner_depth = depth;
    loop {
        ctx.xml.buf.clear();
        match ctx.xml.reader.read_event_into(ctx.xml.buf) {
            Event::Start(e) => {
                inner_depth += 1;
                check_depth(inner_depth, ctx.xml.limits.max_nesting_depth)?;
                let (attrs, _) = collect_attributes(&e);
                if let Some(local) = media_local_name(&e, ctx.xml.reader) {
                    let element = e.into_owned();
                    in_element_scope(ctx, &element, |ctx| {
                        let form = ElementForm::Start;
                        parse_item_media(ctx, &local, &attrs, entry, inner_depth, form)
                    })?;
                } else {
                    skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, inner_depth)?;
                }
                inner_depth = inner_depth.saturating_sub(1);
            }
            Event::Empty(e) => {
                let (attrs, _) = collect_attributes(&e);
                if let Some(local) = media_local_name(&e, ctx.xml.reader) {
                    parse_item_media(ctx, &local, &attrs, entry, inner_depth, ElementForm::Empty)?;
                }
            }
            Event::End(_) | Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}

/// Parse children of `<media:content>`, collecting nested `media:thumbnail` elements.
///
/// Python feedparser collects all `media:thumbnail` elements into `entry.media_thumbnail`
/// regardless of whether they are top-level or nested inside `media:content`.
fn parse_media_content_children(ctx: &mut EntryCtx, entry: &mut Entry, depth: usize) -> Result<()> {
    let mut inner_depth = depth;
    loop {
        ctx.xml.buf.clear();
        match ctx.xml.reader.read_event_into(ctx.xml.buf) {
            Event::Start(e) => {
                inner_depth += 1;
                check_depth(inner_depth, ctx.xml.limits.max_nesting_depth)?;
                push_nested_thumbnail(&e, ctx.xml.reader, ctx.xml.limits, entry);
                skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, inner_depth)?;
                inner_depth = inner_depth.saturating_sub(1);
            }
            Event::Empty(e) => {
                push_nested_thumbnail(&e, ctx.xml.reader, ctx.xml.limits, entry);
            }
            Event::End(_) | Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}

/// The local name of `element` when it belongs to Media RSS.
fn media_local_name(element: &BytesStart<'_>, reader: &XmlReader<'_>) -> Option<String> {
    match classify(element.name().as_ref(), &[], reader) {
        ElementNamespace::Media(local) => Some(local.to_owned()),
        _ => None,
    }
}

/// Adds `element` to `entry.media_thumbnail` when it is a `media:thumbnail` with a URL.
fn push_nested_thumbnail(
    element: &BytesStart<'_>,
    reader: &XmlReader<'_>,
    limits: &ParserLimits,
    entry: &mut Entry,
) {
    if media_local_name(element, reader).as_deref() != Some("thumbnail") {
        return;
    }
    let (attrs, _) = collect_attributes(element);
    if let Some(thumb) = build_media_thumbnail(&attrs, limits) {
        entry
            .media_thumbnail
            .try_push_limited(thumb, limits.max_enclosures);
    }
}

/// Parse one `media:*` element at feed (channel) level.
pub(super) fn parse_feed_media(
    xml: &mut XmlCtx,
    media_element: &str,
    attrs: &[(Vec<u8>, String)],
    feed: &mut FeedMeta,
    depth: usize,
    form: ElementForm,
) -> Result<()> {
    match media_element {
        "thumbnail" => {
            if let Some(thumb) = build_media_thumbnail(attrs, xml.limits) {
                feed.media_thumbnail
                    .try_push_limited(thumb, xml.limits.max_enclosures);
            }
            if !form.is_empty() {
                skip_element(xml.reader, xml.buf, xml.limits, depth)?;
            }
        }
        "content" => {
            if let Some(content) = build_media_content(attrs, xml.limits) {
                feed.media_content
                    .try_push_limited(content, xml.limits.max_enclosures);
            }
            if !form.is_empty() {
                skip_element(xml.reader, xml.buf, xml.limits, depth)?;
            }
        }
        "rating" | "keywords" => {
            if !form.is_empty() {
                let scheme = find_attribute(attrs, b"scheme").map(str::to_owned);
                let text = read_text(xml.reader, xml.buf, xml.limits);
                media_rss::handle_feed_element(media_element, scheme.as_deref(), &text, feed);
                if media_element == "keywords" {
                    for term in keywords(&text) {
                        push_tag(&mut feed.tags, Tag::new(term), xml.limits.max_tags);
                    }
                }
            }
        }
        _ => {
            if !form.is_empty() {
                skip_element(xml.reader, xml.buf, xml.limits, depth)?;
            }
        }
    }
    Ok(())
}
