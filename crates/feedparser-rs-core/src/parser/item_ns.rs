//! Namespace classification, and dispatch for item and entry children, shared by the
//! RSS 2.0, RSS 1.0 and Atom parsers.
//!
//! Each parser claims the core elements of its format and hands every other element
//! to [`dispatch_item_namespace`], so namespace support cannot drift between formats.

use std::collections::HashMap;

use quick_xml::events::BytesStart;

use super::{
    atom::parse_rss_atom_element,
    common::{
        ElementForm, LimitedCollectionExt, MALFORMED_ATTRIBUTES_ERROR, collect_attributes,
        is_geo_coordinate, parse_georss_where, read_dc_text, read_item_prose, read_item_text,
        skip_element,
    },
    context::{EntryCtx, XmlReader, same_namespace},
    itunes::parse_item_itunes,
    media::parse_item_media,
    rss::{PodcastElement, parse_item_podcast},
};
use crate::{
    error::Result,
    namespace::{cc, content, dublin_core, georss, namespaces as uris, slash, threading},
    types::{Enclosure, Entry, Link, Person, Url},
};

/// The namespace of one element, holding its local name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ElementNamespace<'a> {
    Atom(&'a str),
    DublinCore(&'a str),
    Content(&'a str),
    Media(&'a str),
    Itunes(&'a str),
    Podcast(&'a str),
    GeoRss(&'a str),
    Geo(&'a str),
    Slash(&'a str),
    Wfw(&'a str),
    Threading(&'a str),
    CreativeCommons(&'a str),
    /// Read at channel and feed level only.
    Syndication(&'a str),
    /// No namespace, or the namespace of the feed format itself.
    Unprefixed(&'a str),
    /// A namespace the parser does not read.
    Unknown,
}

type Variant<'a> = fn(&'a str) -> ElementNamespace<'a>;

fn variant_by_uri<'a>(uri: &str) -> Option<Variant<'a>> {
    let variant: Variant<'a> = match uri {
        uris::ATOM | "http://purl.org/atom/ns#" => ElementNamespace::Atom,
        uris::DUBLIN_CORE => ElementNamespace::DublinCore,
        uris::CONTENT => ElementNamespace::Content,
        uris::MEDIA => ElementNamespace::Media,
        uris::ITUNES => ElementNamespace::Itunes,
        uris::PODCAST => ElementNamespace::Podcast,
        uris::GEORSS => ElementNamespace::GeoRss,
        uris::GEO => ElementNamespace::Geo,
        uris::SLASH => ElementNamespace::Slash,
        uris::WFW => ElementNamespace::Wfw,
        uris::THREADING => ElementNamespace::Threading,
        uris::CC | uris::CREATIVE_COMMONS => ElementNamespace::CreativeCommons,
        uris::SYNDICATION => ElementNamespace::Syndication,
        _ => return None,
    };
    Some(variant)
}

/// The conventional prefix, honoured when the document declares no known URI for it.
fn variant_by_prefix<'a>(prefix: &str) -> Option<Variant<'a>> {
    let variant: Variant<'a> = match prefix {
        "atom" | "atom10" => ElementNamespace::Atom,
        "dc" => ElementNamespace::DublinCore,
        "content" => ElementNamespace::Content,
        "media" => ElementNamespace::Media,
        "itunes" => ElementNamespace::Itunes,
        "podcast" => ElementNamespace::Podcast,
        "georss" => ElementNamespace::GeoRss,
        "geo" => ElementNamespace::Geo,
        "slash" => ElementNamespace::Slash,
        "wfw" => ElementNamespace::Wfw,
        "thr" => ElementNamespace::Threading,
        "cc" | "creativeCommons" => ElementNamespace::CreativeCommons,
        "sy" | "syn" => ElementNamespace::Syndication,
        _ => return None,
    };
    Some(variant)
}

fn is_valid_local_name(local: &str) -> bool {
    !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// Classifies an element name. `own` lists the namespace URIs of the feed format, and
/// `namespace_of` resolves a prefix (`None` for the default namespace) in scope.
pub(super) fn classify<'a, 'u>(
    qname: &'a str,
    own: &[&str],
    namespace_of: impl Fn(Option<&str>) -> Option<&'u str>,
) -> ElementNamespace<'a> {
    let (prefix, local) = match qname.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, qname),
    };
    if !is_valid_local_name(local) {
        return ElementNamespace::Unknown;
    }
    let uri = namespace_of(prefix).filter(|uri| !uri.is_empty());
    if uri.is_some_and(|uri| own.iter().any(|known| same_namespace(uri, known))) {
        return ElementNamespace::Unprefixed(local);
    }
    let known = uri.and_then(variant_by_uri);
    let variant = match prefix {
        Some(prefix) => known.or_else(|| variant_by_prefix(prefix)),
        None if uri.is_none() => Some(ElementNamespace::Unprefixed as Variant<'a>),
        None => known,
    };
    variant.map_or(ElementNamespace::Unknown, |variant| variant(local))
}

/// Classifies a child of `media:*` or `itunes:category`, resolving prefixes in scope.
///
/// A prefix that the root binds to a vocabulary and an inner element rebinds to an
/// unknown namespace is foreign here, not the conventional prefix.
pub(super) fn classify_nested<'a>(
    qname: &'a str,
    reader: &XmlReader<'_>,
    root: &HashMap<String, String>,
) -> ElementNamespace<'a> {
    let rebound = qname.split_once(':').is_some_and(|(prefix, _)| {
        root.get(prefix)
            .is_some_and(|uri| variant_by_uri(uri).is_some())
            && reader
                .namespace_of(Some(prefix))
                .is_some_and(|uri| variant_by_uri(uri).is_none())
    });
    if rebound {
        return ElementNamespace::Unknown;
    }
    classify(qname, &[], |prefix| reader.namespace_of(prefix))
}

/// The name a format compares with its core elements: a name without a prefix, or the
/// local name of a prefix bound to the format's own namespace. Empty otherwise.
pub(super) fn core_name<'a>(qname: &'a str, namespace: &ElementNamespace<'a>) -> &'a str {
    if !qname.contains(':') {
        return qname;
    }
    match namespace {
        ElementNamespace::Unprefixed(local) => local,
        _ => "",
    }
}

/// Link, id and enclosure bookkeeping of one RSS `<item>`.
#[derive(Default)]
pub(super) struct RssItem {
    /// Whether an explicit `<link>` or alternate `atom:link` was seen.
    pub has_explicit_link: bool,
    /// The `isPermaLink` value of the `<guid>` that currently provides the id.
    pub guid_is_permalink: Option<bool>,
    /// The alternate link taken from a permalink `<guid>` until a real one arrives.
    pub provisional_link: Option<Url>,
    atom_enclosures: Vec<Url>,
}

impl RssItem {
    /// Records an explicit alternate link: the last one sets `entry.link`.
    pub fn set_alternate(&mut self, entry: &mut Entry, link: Link, max_links: usize) {
        if let Some(provisional) = self.provisional_link.take() {
            entry
                .links
                .retain(|l| l.rel.as_deref() != Some("alternate") || l.href != provisional);
        }
        entry.link = Some(link.href.to_string());
        self.has_explicit_link = true;
        let known = entry
            .links
            .iter()
            .any(|l| l.rel.as_deref() == Some("alternate") && l.href == link.href);
        if !known {
            entry.links.try_push_limited(link, max_links);
        }
    }

    /// Adds the enclosure of an `atom:link`, unless one with its URL exists.
    pub fn add_atom_enclosure(
        &mut self,
        entry: &mut Entry,
        link: Link,
        enclosure: Enclosure,
        limits: &crate::ParserLimits,
    ) {
        if entry.enclosures.iter().any(|e| e.url == enclosure.url) {
            return;
        }
        if self.atom_enclosures.len() < limits.max_enclosures {
            self.atom_enclosures.push(enclosure.url.clone());
        }
        entry
            .links
            .try_push_limited(link, limits.max_links_per_entry);
        entry
            .enclosures
            .try_push_limited(enclosure, limits.max_enclosures);
    }

    /// Whether an `atom:link` already provided the enclosure at `url`.
    pub fn has_atom_enclosure(&self, url: &Url) -> bool {
        self.atom_enclosures.contains(url)
    }
}

/// The format of the item that holds the element, with its format-specific state.
pub(super) enum ItemFormat<'s> {
    /// RSS 2.0 or RSS 1.0: of two values for one field, the last one wins.
    Rss(&'s mut RssItem),
    /// Atom: the first author wins.
    Atom,
}

/// Lists `person` among the authors and makes it the entry's author.
pub(super) fn add_last_author(entry: &mut Entry, person: Person, max_authors: usize) {
    entry.set_author(person.clone());
    entry.authors.try_push_limited(person, max_authors);
}

/// Reads one item child that is not a core element of its format, consuming it.
pub(super) fn dispatch_item_namespace(
    ctx: &mut EntryCtx,
    format: &mut ItemFormat<'_>,
    namespace: ElementNamespace<'_>,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<()> {
    let consumed = match namespace {
        ElementNamespace::Atom(local) => {
            parse_rss_atom_element(ctx, format, local, element, entry, depth, form)
        }
        ElementNamespace::DublinCore(local) => {
            parse_dc(ctx, format, local, entry, form);
            true
        }
        ElementNamespace::Content(local) => {
            parse_content_module(ctx, local, entry, form);
            true
        }
        ElementNamespace::Media(local) => {
            let attrs = collect_attributes(element).0;
            parse_item_media(ctx, local, &attrs, entry, depth, form)?;
            true
        }
        ElementNamespace::Itunes(local) => {
            parse_itunes(ctx, format, local, element, entry, depth, form)?
        }
        ElementNamespace::Podcast(local) => parse_podcast(ctx, local, element, entry, depth, form)?,
        ElementNamespace::GeoRss(local) => parse_georss(ctx, local, entry, depth, form)?,
        ElementNamespace::Geo(local) => {
            // Wrappers such as geo:Point stay unconsumed so their children are read.
            if is_geo_coordinate(local) {
                let text = read_item_text(&mut ctx.xml, form);
                georss::handle_entry_geo_element(local.as_bytes(), &text, entry);
            }
            return Ok(());
        }
        ElementNamespace::Slash(local) => {
            let text = read_item_text(&mut ctx.xml, form);
            slash::handle_slash_entry_element(local, &text, entry);
            true
        }
        ElementNamespace::Wfw(local) => {
            let text = read_item_text(&mut ctx.xml, form);
            if !text.is_empty() {
                slash::handle_wfw_entry_element(local, &text, entry);
            }
            true
        }
        ElementNamespace::Threading(local) => parse_threading(ctx, local, element, entry, form),
        ElementNamespace::CreativeCommons(local) => parse_cc(ctx, local, element, entry, form),
        ElementNamespace::Unprefixed(local) => {
            parse_unprefixed(ctx, format, local, element, entry, depth, form)?
        }
        ElementNamespace::Syndication(_) | ElementNamespace::Unknown => false,
    };
    if !consumed && !form.is_empty() {
        skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
    }
    Ok(())
}

fn parse_dc(
    ctx: &mut EntryCtx,
    format: &ItemFormat<'_>,
    local: &str,
    entry: &mut Entry,
    form: ElementForm,
) {
    let text = if form.is_empty() {
        String::new()
    } else {
        read_dc_text(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, local)
    };
    if text.is_empty() {
        if matches!(format, ItemFormat::Rss(_)) {
            record_empty_dc_element(local, entry, ctx.xml.limits.max_tags);
        }
        return;
    }
    dublin_core::handle_entry_element(local, &text, entry, ctx.xml.limits);
    if local == "creator" && matches!(format, ItemFormat::Rss(_)) {
        entry.set_author(Person::from_name(&text));
    }
}

/// Records that an empty Dublin Core element was present, without overwriting an
/// earlier value or adding an empty person or tag.
fn record_empty_dc_element(element: &str, entry: &mut Entry, max_tags: usize) {
    match element {
        "creator" => {
            entry.dc_creator.get_or_insert_default();
        }
        "subject" => {
            entry.dc_subject.try_push_limited(String::new(), max_tags);
        }
        "rights" => {
            entry.rights.get_or_insert_default();
            entry.dc_rights.get_or_insert_default();
        }
        // Anything else would store an empty value that blocks a later one.
        _ => {}
    }
}

fn parse_content_module(ctx: &mut EntryCtx, local: &str, entry: &mut Entry, form: ElementForm) {
    let text = read_item_prose(&mut ctx.xml, form);
    if !text.as_str().is_empty() {
        content::handle_entry_prose(
            local,
            text,
            entry,
            ctx.lang,
            ctx.base.base(),
            ctx.xml.limits,
        );
    }
}

fn parse_itunes(
    ctx: &mut EntryCtx,
    format: &ItemFormat<'_>,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    let attrs = if local == "image" {
        collect_attributes(element).0
    } else {
        Vec::new()
    };
    parse_item_itunes(ctx, format, local, &attrs, entry, depth, form)
}

fn parse_podcast(
    ctx: &mut EntryCtx,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    let (attrs, has_attr_errors) = collect_attributes(element);
    if has_attr_errors {
        ctx.bozo_reason.get_or_insert(MALFORMED_ATTRIBUTES_ERROR);
    }
    let name = element.name();
    let podcast = PodcastElement {
        qname: name.as_ref().as_bytes(),
        local,
        attrs: &attrs,
        depth,
        form,
    };
    parse_item_podcast(&mut ctx.xml, &podcast, entry)
}

fn parse_georss(
    ctx: &mut EntryCtx,
    local: &str,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    if local != "where" {
        let text = read_item_text(&mut ctx.xml, form);
        georss::handle_entry_element(local.as_bytes(), &text, entry, ctx.xml.limits);
    } else if !form.is_empty() {
        let (location, bozo_reason) =
            parse_georss_where(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
        if let Some(reason) = bozo_reason {
            ctx.bozo_reason.get_or_insert(reason);
        }
        if let Some(location) = location {
            georss::merge_geometry(&mut entry.r#where, location);
        }
    }
    Ok(true)
}

/// Atom Threading Extensions (RFC 4685).
fn parse_threading(
    ctx: &mut EntryCtx,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) -> bool {
    match local {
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
            false
        }
        "total" => {
            let text = read_item_text(&mut ctx.xml, form);
            threading::handle_total(&text, entry);
            true
        }
        _ => false,
    }
}

fn parse_cc(
    ctx: &mut EntryCtx,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    form: ElementForm,
) -> bool {
    if local != "license" {
        return false;
    }
    let attrs = collect_attributes(element).0;
    let text = read_item_text(&mut ctx.xml, form);
    if let Some(url) = cc::accepted_license_url(&attrs, &text) {
        entry.license = Some(url);
    }
    cc::handle_entry_element(local.as_bytes(), &attrs, &text, entry, ctx.xml.limits);
    true
}

/// An unprefixed element that is not core: iTunes elements written without their
/// prefix, then `license`.
fn parse_unprefixed(
    ctx: &mut EntryCtx,
    format: &ItemFormat<'_>,
    local: &str,
    element: &BytesStart<'_>,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    if parse_itunes(ctx, format, local, element, entry, depth, form)? {
        return Ok(true);
    }
    if local != "license" {
        return Ok(false);
    }
    let text = read_item_text(&mut ctx.xml, form);
    if !text.is_empty() {
        entry.license = Some(text);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve<'u>(qname: &'u str, bound: &[(&str, &'u str)]) -> ElementNamespace<'u> {
        classify(qname, &[], |prefix| {
            bound
                .iter()
                .find(|(p, _)| Some(*p) == prefix)
                .map(|(_, uri)| *uri)
        })
    }

    #[test]
    fn test_classify_by_bound_uri_and_conventional_prefix() {
        let bound = [("dublin", uris::DUBLIN_CORE), ("n-sy", uris::SYNDICATION)];
        assert_eq!(
            resolve("dublin:creator", &bound),
            ElementNamespace::DublinCore("creator")
        );
        assert_eq!(
            resolve("n-sy:updatePeriod", &bound),
            ElementNamespace::Syndication("updatePeriod")
        );
        assert_eq!(
            resolve("media:content-type", &[]),
            ElementNamespace::Media("content-type")
        );
        assert_eq!(resolve("foo:creator", &bound), ElementNamespace::Unknown);
    }

    #[test]
    fn test_undeclared_atom_content_and_cc_prefixes_are_read() -> Result<()> {
        let feed = crate::parse(
            br#"<rss version="2.0"><channel><item><atom:link rel="alternate" href="http://a/e"/><content:encoded>body</content:encoded><cc:license rdf:resource="http://a/l"/></item></channel></rss>"#,
        )?;
        let entry = &feed.entries[0];
        assert_eq!(entry.link.as_deref(), Some("http://a/e"));
        assert_eq!(entry.content[0].value, "body");
        assert_eq!(entry.license.as_deref(), Some("http://a/l"));
        assert!(feed.bozo);
        Ok(())
    }

    #[test]
    fn test_classify_rejects_invalid_local_names() {
        for qname in [
            "dc:../../etc/passwd",
            "dc:invalid<tag>",
            "dc:tag&name",
            "dc:tag;name",
            "dc:tag/name",
            "dc:tag\\name",
            "dc:",
            "../../etc/passwd",
        ] {
            assert_eq!(resolve(qname, &[]), ElementNamespace::Unknown, "{qname}");
        }
    }

    #[test]
    fn test_nested_media_is_read_under_a_misspelled_root_uri() -> Result<()> {
        let feed = crate::parse(
            br#"<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss"><channel><item><media:group><media:content url="http://a/m"/></media:group></item></channel></rss>"#,
        )?;
        let urls: Vec<&str> = feed.entries[0]
            .media_content
            .iter()
            .map(|c| c.url.as_str())
            .collect();
        assert_eq!(urls, ["http://a/m"]);
        Ok(())
    }
}
