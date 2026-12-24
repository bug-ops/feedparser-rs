//! Namespace dispatch for channel and feed children, shared by the RSS 2.0, RSS 1.0
//! and Atom parsers.
//!
//! The feed-level mirror of [`super::item_ns::dispatch_item_namespace`]: each parser
//! claims the core elements of its format and hands every other element to
//! [`dispatch_feed_namespace`].

use quick_xml::events::BytesStart;

use super::{
    atom::{is_blank_person, parse_person},
    common::{
        ElementForm, LimitedCollectionExt, MALFORMED_ATTRIBUTES_ERROR, collect_attributes,
        find_attribute, is_geo_coordinate, parse_georss_where, read_dc_text, read_text,
        skip_element,
    },
    context::XmlCtx,
    item_ns::ElementNamespace,
    itunes::parse_feed_itunes,
    media::parse_feed_media,
    rss::{PodcastElement, parse_channel_podcast},
};
use crate::{
    error::Result,
    namespace::{cc, dublin_core, georss, syndication},
    types::{Link, ParsedFeed, Url},
    util::{base_url::BaseUrlContext, text::truncate_to_length},
};

/// Reads one channel or feed child that is not a core element of its format.
///
/// The element is consumed, except a W3C Geo wrapper such as `geo:Point`, which stays
/// open so that the caller reads its coordinates. On error the caller drains to the
/// end of the element.
pub(super) fn dispatch_feed_namespace(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    namespace: ElementNamespace<'_>,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: &mut usize,
    form: ElementForm,
) -> Result<()> {
    let consumed = match namespace {
        ElementNamespace::Atom(local) => {
            parse_atom_element(xml, base, local, element, feed, *depth, form)?
        }
        ElementNamespace::DublinCore(local) => {
            if !form.is_empty() {
                let text = read_dc_text(xml.reader, xml.buf, xml.limits, local);
                dublin_core::handle_feed_element_in(
                    local,
                    &text,
                    &mut feed.feed,
                    xml.limits,
                    base.base(),
                );
            }
            true
        }
        ElementNamespace::Media(local) => {
            let attrs = collect_attributes(element).0;
            parse_feed_media(xml, local, &attrs, &mut feed.feed, *depth, form)?;
            true
        }
        ElementNamespace::Itunes(local) => {
            parse_itunes(xml, base, local, element, feed, depth, form)?
        }
        ElementNamespace::Podcast(local) => parse_podcast(xml, local, element, feed, *depth, form)?,
        ElementNamespace::GeoRss(local) => {
            parse_georss(xml, local, feed, *depth, form)?;
            true
        }
        ElementNamespace::Geo(local) => {
            // Wrappers such as geo:Point stay unconsumed so their children are read.
            if !form.is_empty() && is_geo_coordinate(local) {
                let text = read_text(xml.reader, xml.buf, xml.limits);
                georss::handle_feed_geo_element(local.as_bytes(), &text, &mut feed.feed);
            }
            return Ok(());
        }
        ElementNamespace::Syndication(local) => {
            if !form.is_empty() {
                let text = read_text(xml.reader, xml.buf, xml.limits);
                syndication::handle_feed_element(local, &text, &mut feed.feed);
            }
            true
        }
        ElementNamespace::CreativeCommons(local) => parse_cc(xml, local, element, feed, form),
        ElementNamespace::Unprefixed(local) => {
            parse_unprefixed(xml, base, local, element, feed, depth, form)?
        }
        ElementNamespace::Content(_)
        | ElementNamespace::Slash(_)
        | ElementNamespace::Wfw(_)
        | ElementNamespace::Threading(_)
        | ElementNamespace::Unknown => false,
    };
    if !consumed && !form.is_empty() {
        skip_element(xml.reader, xml.buf, xml.limits, *depth)?;
    }
    Ok(())
}

/// Reads the `atom:link`, `atom:id` and `atom:author` of an RSS channel.
fn parse_atom_element(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    match local {
        "link" => {
            add_atom_link(xml, base, &collect_attributes(element).0, feed);
            if !form.is_empty() {
                skip_element(xml.reader, xml.buf, xml.limits, depth)?;
            }
        }
        "id" if !form.is_empty() => {
            let id = read_text(xml.reader, xml.buf, xml.limits);
            if !id.is_empty() {
                feed.feed.id = Some(base.resolve_reference_or_keep(id));
            }
        }
        "author" if !form.is_empty() => {
            let mut depth = depth;
            let (person, rejected_uri_bytes) =
                parse_person(xml.reader, xml.buf, xml.limits, &mut depth, base)?;
            if !is_blank_person(&person, rejected_uri_bytes) {
                if feed.feed.author.is_none() {
                    feed.feed.set_author(person.clone());
                }
                feed.feed
                    .authors
                    .try_push_limited(person, xml.limits.max_authors);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn add_atom_link(
    xml: &XmlCtx,
    base: &BaseUrlContext,
    attrs: &[(Vec<u8>, String)],
    feed: &mut ParsedFeed,
) {
    let max = xml.limits.max_attribute_length;
    let attr = |key| find_attribute(attrs, key).map(|value| truncate_to_length(value, max));
    // Empty covers both a missing target and a URL blanked for its scheme.
    let Some(href) = attr(b"href")
        .filter(|href| !href.is_empty())
        .map(|href| base.resolve_safe(&href))
        .filter(|href| !href.is_empty())
    else {
        return;
    };
    let rel = attr(b"rel");
    if feed.feed.next_url.is_none() && rel.as_deref() == Some("next") {
        feed.feed.next_url = Some(href.as_str().into());
    }
    feed.feed.links.try_push_limited(
        Link {
            href: href.into(),
            rel: rel.map(Into::into),
            link_type: attr(b"type").map(Into::into),
            ..Default::default()
        },
        xml.limits.max_links_per_feed,
    );
}

fn parse_itunes(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: &mut usize,
    form: ElementForm,
) -> Result<bool> {
    let attrs = if matches!(local, "image" | "category") {
        collect_attributes(element).0
    } else {
        Vec::new()
    };
    parse_feed_itunes(xml, base, local, &attrs, &mut feed.feed, depth, form)
}

fn parse_podcast(
    xml: &mut XmlCtx,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    let (attrs, has_attr_errors) = collect_attributes(element);
    if has_attr_errors {
        feed.bozo = true;
        feed.bozo_exception
            .get_or_insert_with(|| MALFORMED_ATTRIBUTES_ERROR.to_string());
    }
    let name = element.name();
    let podcast = PodcastElement {
        qname: name.as_ref().as_bytes(),
        local,
        attrs: &attrs,
        depth,
        form,
    };
    parse_channel_podcast(xml, &podcast, &mut feed.feed)
}

fn parse_georss(
    xml: &mut XmlCtx,
    local: &str,
    feed: &mut ParsedFeed,
    depth: usize,
    form: ElementForm,
) -> Result<()> {
    if form.is_empty() {
        return Ok(());
    }
    if local != "where" {
        let text = read_text(xml.reader, xml.buf, xml.limits);
        georss::handle_feed_element(local.as_bytes(), &text, &mut feed.feed, xml.limits);
        return Ok(());
    }
    let (location, bozo_reason) = parse_georss_where(xml.reader, xml.buf, xml.limits, depth)?;
    if let Some(reason) = bozo_reason
        && !feed.bozo
    {
        feed.bozo = true;
        feed.bozo_exception = Some(reason.to_string());
    }
    if let Some(location) = location {
        georss::merge_geometry(&mut feed.feed.r#where, location);
    }
    Ok(())
}

/// A Creative Commons license sets `license` and adds a `rel="license"` link.
fn parse_cc(
    xml: &mut XmlCtx,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    form: ElementForm,
) -> bool {
    if local != "license" {
        return false;
    }
    let attrs = collect_attributes(element).0;
    let text = if form.is_empty() {
        String::new()
    } else {
        read_text(xml.reader, xml.buf, xml.limits)
    };
    if let Some(url) = cc::accepted_license_url(&attrs, &text) {
        url.store_in(&mut feed.feed.license);
    }
    cc::handle_feed_element(local.as_bytes(), &attrs, &text, &mut feed.feed, xml.limits);
    true
}

/// An unprefixed element that is not core: iTunes elements written without their
/// prefix, then `license`.
fn parse_unprefixed(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    local: &str,
    element: &BytesStart<'_>,
    feed: &mut ParsedFeed,
    depth: &mut usize,
    form: ElementForm,
) -> Result<bool> {
    if parse_itunes(xml, base, local, element, feed, depth, form)? {
        return Ok(true);
    }
    if local != "license" {
        return Ok(false);
    }
    if !form.is_empty() {
        let text = read_text(xml.reader, xml.buf, xml.limits);
        if !text.is_empty() {
            Url::new(text).store_in(&mut feed.feed.license);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::{error::Result, parse, types::ParsedFeed};

    fn channel(body: &str) -> Result<ParsedFeed> {
        parse(
            format!(
                r#"<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel>{body}</channel></rss>"#
            )
            .as_bytes(),
        )
    }

    #[test]
    fn test_channel_atom_links() -> Result<()> {
        let feed = channel(
            r#"<atom:link/><atom:link href=""/><atom:link href="javascript:alert(1)"/><atom:link rel="next" type="a/b" href="http://a/2"></atom:link><atom:link rel="next" href="http://a/3"/><title>T</title>"#,
        )?;
        let hrefs: Vec<&str> = feed.feed.links.iter().map(|l| l.href.as_str()).collect();
        assert_eq!(hrefs, ["http://a/2", "http://a/3"]);
        assert_eq!(feed.feed.links[0].rel.as_deref(), Some("next"));
        assert_eq!(feed.feed.links[0].link_type.as_deref(), Some("a/b"));
        assert_eq!(feed.feed.next_url.as_deref(), Some("http://a/2"));
        assert_eq!(feed.feed.title.as_deref(), Some("T"));
        assert!(!feed.bozo);
        Ok(())
    }

    #[test]
    fn test_channel_atom_id_and_author() -> Result<()> {
        let feed = channel(
            r"<atom:id/><atom:id></atom:id><atom:author/><atom:author></atom:author><atom:id>urn:f</atom:id><atom:author><atom:name>N</atom:name></atom:author><atom:author><atom:name>M</atom:name></atom:author><atom:subtitle>skipped</atom:subtitle>",
        )?;
        assert_eq!(feed.feed.id.as_deref(), Some("urn:f"));
        assert_eq!(feed.feed.author.as_deref(), Some("N"));
        assert_eq!(feed.feed.authors.len(), 2);
        assert_eq!(feed.feed.subtitle, None);
        assert!(!feed.bozo);
        Ok(())
    }
}
