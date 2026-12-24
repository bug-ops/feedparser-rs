//! Resolves the relative URLs of a JSON Feed against the document base.
//!
//! JSON Feed has no `xml:base`, so the base is known only for a fetched document. This
//! runs before entries inherit the feed's authors, which are then already resolved.

use crate::{
    types::{Entry, FeedMeta, Person, Url},
    util::base_url::BaseUrlContext,
};

/// Joins every relative URL member of `feed` and `entries` to `base` and records the base
/// on the content blocks. Without a base they are left as parsed.
pub(super) fn resolve_urls(feed: &mut FeedMeta, entries: &mut [Entry], base: &BaseUrlContext) {
    if base.base().is_none() {
        return;
    }
    resolve_feed(feed, base);
    for entry in entries {
        resolve_entry(entry, base);
    }
}

fn resolve_feed(feed: &mut FeedMeta, base: &BaseUrlContext) {
    let members = [
        &mut feed.link,
        &mut feed.icon,
        &mut feed.logo,
        &mut feed.next_url,
    ];
    for member in members.into_iter().flatten() {
        resolve_string(member, base);
    }
    for link in &mut feed.links {
        resolve_newtype(&mut link.href, base);
    }
    for person in feed.authors.iter_mut().chain(&mut feed.author_detail) {
        resolve_person(person, base);
    }
}

fn resolve_entry(entry: &mut Entry, base: &BaseUrlContext) {
    for member in [&mut entry.link, &mut entry.external_url]
        .into_iter()
        .flatten()
    {
        resolve_string(member, base);
    }
    for link in &mut entry.links {
        resolve_newtype(&mut link.href, base);
    }
    if let Some(image) = &mut entry.image {
        resolve_newtype(&mut image.url, base);
    }
    for enclosure in &mut entry.enclosures {
        resolve_newtype(&mut enclosure.url, base);
    }
    for person in entry.authors.iter_mut().chain(&mut entry.author_detail) {
        resolve_person(person, base);
    }
    for content in &mut entry.content {
        content.base = base.base().map(String::from);
    }
}

fn resolve_person(person: &mut Person, base: &BaseUrlContext) {
    for member in [&mut person.uri, &mut person.avatar].into_iter().flatten() {
        resolve_string(member, base);
    }
}

fn resolve_string(url: &mut String, base: &BaseUrlContext) {
    if let Some(resolved) = base.resolve_reference(url) {
        *url = resolved;
    }
}

fn resolve_newtype(url: &mut Url, base: &BaseUrlContext) {
    if let Some(resolved) = base.resolve_reference(url.as_str()) {
        *url = resolved.into();
    }
}
