//! iTunes namespace handling shared by the RSS 2.0 and Atom parsers.
//!
//! Feed-level elements, item/entry-level elements and the post-parse promotions into
//! the standard fields live here once, so RSS and Atom cannot drift apart.

use quick_xml::events::{BytesStart, Event};

use super::{
    common::{
        ElementForm, LimitedCollectionExt, check_depth, collect_attributes, find_attribute,
        guessed_construct, itunes_entry_meta, itunes_feed_meta, keywords, push_tag,
        read_item_prose, read_item_text, read_prose, read_text, skip_element,
    },
    context::{EntryCtx, XmlCtx, XmlReader},
    item_ns::{ElementNamespace, ItemFormat, add_last_author, classify},
};
use crate::{
    ParserLimits,
    error::Result,
    types::{
        Email, Entry, EntryField, FeedField, FeedMeta, Image, ItunesCategory, ItunesEntryMeta,
        ItunesFeedMeta, ItunesOwner, Person, Tag, Url, parse_explicit,
    },
    util::{base_url::BaseUrlContext, text::truncate_to_length, url_scheme::is_unacceptable},
};

const ITUNES_SCHEME: &str = "http://www.itunes.com/";

type Attrs<'a> = &'a [(Vec<u8>, String)];

/// The `href` of an `itunes:image`; a blank one must not replace an earlier image.
fn non_blank_href(attrs: Attrs<'_>) -> Option<&str> {
    find_attribute(attrs, b"href").filter(|href| !href.trim().is_empty())
}

/// Whether `new`, which the scheme check would blank, would replace a URL it keeps (#796).
fn would_blank(new: &str, kept: Option<&str>) -> bool {
    let survives = |url: &str| !url.is_empty() && !is_unacceptable(url);
    !survives(new) && kept.is_some_and(survives)
}

/// Stores the href of an `itunes:image`, unless it would blank the URL already stored.
fn store_image_href(slot: &mut Option<Url>, href: &str, max_length: usize) {
    let url = truncate_to_length(href, max_length);
    if !would_blank(&url, slot.as_deref()) {
        *slot = Some(url.into());
    }
}

/// Parses one iTunes element at feed (channel) level.
///
/// Returns `Ok(true)` when `local` is a recognised iTunes element and was consumed.
pub(super) fn parse_feed_itunes(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    local: &str,
    attrs: Attrs,
    feed: &mut FeedMeta,
    depth: &mut usize,
    form: ElementForm,
) -> Result<bool> {
    match local {
        "owner" => {
            if !form.is_empty()
                && let Ok(owner) = parse_itunes_owner(xml.reader, xml.buf, xml.limits, depth)
            {
                itunes_feed_meta(feed).owner = Some(owner);
            }
        }
        "category" => parse_itunes_category(xml, attrs, feed, form),
        "image" => {
            if let Some(href) = non_blank_href(attrs) {
                let slot = &mut itunes_feed_meta(feed).image;
                store_image_href(slot, href, xml.limits.max_attribute_length);
            }
            if !form.is_empty() {
                skip_element(xml.reader, xml.buf, xml.limits, *depth)?;
            }
        }
        _ => return Ok(parse_feed_itunes_text(xml, base, local, feed, form)),
    }
    Ok(true)
}

/// Parses the text-valued feed-level iTunes elements.
///
/// An empty element changes nothing: it neither replaces an earlier value nor
/// creates the iTunes block.
fn parse_feed_itunes_text(
    xml: &mut XmlCtx,
    base: &BaseUrlContext,
    local: &str,
    feed: &mut FeedMeta,
    form: ElementForm,
) -> bool {
    let prose = matches!(local, "subtitle" | "summary");
    let known = prose
        || matches!(
            local,
            "author" | "explicit" | "keywords" | "type" | "complete" | "new-feed-url" | "block"
        );
    if !known {
        return false;
    }
    if form.is_empty() {
        return true;
    }
    let text = if prose {
        read_prose(xml.reader, xml.buf, xml.limits).into_string()
    } else {
        read_text(xml.reader, xml.buf, xml.limits)
    };
    if !text.is_empty() {
        match local {
            "subtitle" => feed.bases.record(FeedField::ItunesSubtitle, base.base()),
            "summary" => feed.bases.record(FeedField::ItunesSummary, base.base()),
            "keywords" => push_keyword_tags(&mut feed.tags, &text, xml.limits.max_tags),
            _ => {}
        }
        store_feed_itunes_text(local, text, xml.limits, itunes_feed_meta(feed));
    }
    true
}

/// Stores `text` in the iTunes field named `local`.
fn store_feed_itunes_text(
    local: &str,
    text: String,
    limits: &ParserLimits,
    meta: &mut ItunesFeedMeta,
) {
    match local {
        "author" => meta.author = Some(text),
        "subtitle" => meta.subtitle = Some(text),
        "summary" => meta.summary = Some(text),
        "explicit" => meta.explicit = parse_explicit(&text),
        "keywords" => {
            meta.keywords = keywords(&text)
                .map(str::to_string)
                .take(limits.max_tags)
                .collect();
        }
        "type" => meta.podcast_type = Some(text),
        "complete" => meta.complete = Some(text.trim().to_string()),
        "new-feed-url" => meta.new_feed_url = Some(text.trim().to_string().into()),
        "block" => meta.block = Some(u8::from(text.trim().eq_ignore_ascii_case("yes"))),
        _ => {}
    }
}

fn itunes_tag(term: &str) -> Tag {
    Tag {
        term: term.into(),
        scheme: Some(ITUNES_SCHEME.into()),
        label: None,
    }
}

fn push_keyword_tags(tags: &mut Vec<Tag>, text: &str, max_tags: usize) {
    for term in keywords(text) {
        if tags.len() >= max_tags {
            break;
        }
        push_tag(tags, itunes_tag(term), max_tags);
    }
}

/// Parses `<itunes:owner>` (name and email children).
fn parse_itunes_owner(
    reader: &mut XmlReader<'_>,
    buf: &mut Vec<u8>,
    limits: &ParserLimits,
    depth: &mut usize,
) -> Result<ItunesOwner> {
    let mut owner = ItunesOwner::default();

    loop {
        match reader.read_event_into(buf) {
            Event::Start(e) => {
                *depth += 1;
                check_depth(*depth, limits.max_nesting_depth)?;

                let tag_name = e.local_name();
                if tag_name.as_ref() == "name" {
                    owner.name = Some(read_text(reader, buf, limits));
                } else if tag_name.as_ref() == "email" {
                    owner.email = Some(read_text(reader, buf, limits));
                } else {
                    skip_element(reader, buf, limits, *depth)?;
                }
                *depth = depth.saturating_sub(1);
            }
            Event::End(_) | Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(owner)
}

/// One step through the children of an `<itunes:category>`.
enum CategoryStep {
    Child(BytesStart<'static>, ElementForm),
    Close,
    Eof,
    Other,
}

/// Reads the next step, skipping a child category that lies beyond the nesting limit.
///
/// `open_depth` is the reader depth inside the innermost open category. An end tag is not
/// classified by name: a prefix declared on its element is already out of scope.
fn next_category_step(xml: &mut XmlCtx, open_depth: Option<usize>) -> CategoryStep {
    xml.buf.clear();
    let event = xml.reader.read_event_into(xml.buf);
    let is_category = |name: &str| {
        name == "category"
            || classify(name, &[], xml.reader) == ElementNamespace::Itunes("category")
    };
    let (start, form) = match event {
        Event::Start(e) if is_category(e.name().as_ref()) => (e.into_owned(), ElementForm::Start),
        Event::Empty(e) if is_category(e.name().as_ref()) => (e.into_owned(), ElementForm::Empty),
        Event::End(_) if open_depth.is_some_and(|depth| xml.reader.depth() < depth) => {
            return CategoryStep::Close;
        }
        Event::Eof => return CategoryStep::Eof,
        _ => return CategoryStep::Other,
    };
    let depth = xml.reader.depth() + usize::from(form.is_empty());
    if depth <= xml.limits.max_nesting_depth {
        return CategoryStep::Child(start, form);
    }
    xml.reader.record_excess_depth();
    if !form.is_empty() {
        loop {
            xml.buf.clear();
            let ended = matches!(xml.reader.read_event_into(xml.buf), Event::Eof);
            if ended || xml.reader.depth() < depth {
                break;
            }
        }
    }
    CategoryStep::Other
}

/// Reads every nested `<itunes:category>` text of an open category, in document order.
///
/// The count is bounded by `max_tags`; categories without `text` are skipped.
fn read_subcategories(xml: &mut XmlCtx) -> Vec<String> {
    let max = xml.limits.max_attribute_length;
    let max_tags = xml.limits.max_tags;
    let mut subcategories: Vec<String> = Vec::new();
    let mut open = vec![xml.reader.depth()];
    while !open.is_empty() {
        match next_category_step(xml, open.last().copied()) {
            CategoryStep::Child(e, form) => {
                if !form.is_empty() {
                    open.push(xml.reader.depth());
                }
                if subcategories.len() < max_tags
                    && let Some(text) = find_attribute(&collect_attributes(&e).0, b"text")
                {
                    subcategories.push(truncate_to_length(text, max));
                }
            }
            CategoryStep::Close => {
                open.pop();
            }
            CategoryStep::Eof => break,
            CategoryStep::Other => {}
        }
    }
    subcategories
}

/// The `text` of a category element, truncated to `max_attribute_length`.
fn category_text(xml: &XmlCtx, attrs: Attrs) -> String {
    find_attribute(attrs, b"text")
        .map_or_default(|v| truncate_to_length(v, xml.limits.max_attribute_length))
}

/// Processes the children of a textless `<itunes:category>` as top-level categories.
///
/// Textless descendants are walked with an explicit counter, not recursion, so the stack
/// stays flat however deep `max_nesting_depth` allows the chain to go.
fn parse_orphan_subcategories(xml: &mut XmlCtx, feed: &mut FeedMeta) {
    let mut open = vec![xml.reader.depth()];
    while !open.is_empty() {
        match next_category_step(xml, open.last().copied()) {
            CategoryStep::Child(e, form) => {
                let text = category_text(xml, &collect_attributes(&e).0);
                if !text.is_empty() {
                    push_category(xml, feed, text, form);
                } else if !form.is_empty() {
                    open.push(xml.reader.depth());
                }
            }
            CategoryStep::Close => {
                open.pop();
            }
            CategoryStep::Eof => break,
            CategoryStep::Other => {}
        }
    }
}

/// Parses `<itunes:category>` with its nested subcategories into tags and categories.
///
/// Every nested subcategory becomes a tag; `ItunesCategory::subcategory` keeps the first.
/// A category without a `text` attribute adds nothing itself, but its children are
/// processed as top-level categories.
fn parse_itunes_category(xml: &mut XmlCtx, attrs: Attrs, feed: &mut FeedMeta, form: ElementForm) {
    let text = category_text(xml, attrs);
    if !text.is_empty() {
        push_category(xml, feed, text, form);
    } else if !form.is_empty() {
        parse_orphan_subcategories(xml, feed);
    }
}

/// Reads the nested subcategories of a category with `text` and stores its tags and entry.
fn push_category(xml: &mut XmlCtx, feed: &mut FeedMeta, text: String, form: ElementForm) {
    let subcategories = if form.is_empty() {
        Vec::new()
    } else {
        read_subcategories(xml)
    };

    let max_tags = xml.limits.max_tags;
    let subcategory = subcategories.first().cloned();
    for term in std::iter::once(&text).chain(&subcategories) {
        feed.tags.try_push_limited(
            Tag {
                term: term.as_str().into(),
                scheme: Some(ITUNES_SCHEME.into()),
                label: None,
            },
            max_tags,
        );
    }
    itunes_feed_meta(feed)
        .categories
        .try_push_limited(ItunesCategory { text, subcategory }, max_tags);
}

/// Parses one iTunes element at item (RSS) or entry (Atom) level.
///
/// Returns `Ok(true)` when `local` is a recognised iTunes element and was consumed.
pub(super) fn parse_item_itunes(
    ctx: &mut EntryCtx,
    format: &ItemFormat<'_>,
    local: &str,
    attrs: Attrs,
    entry: &mut Entry,
    depth: usize,
    form: ElementForm,
) -> Result<bool> {
    if local == "author" {
        let text = read_item_text(&mut ctx.xml, form);
        if !text.is_empty() {
            // Atom keeps an earlier person; in RSS the last one wins.
            if matches!(format, ItemFormat::Rss(_))
                || entry.author.as_deref().is_none_or(str::is_empty)
            {
                add_last_author(entry, Person::from_name(&text), ctx.xml.limits.max_authors);
            }
            itunes_entry_meta(entry).author = Some(text);
        }
        Ok(true)
    } else if local == "keywords" {
        let text = read_item_text(&mut ctx.xml, form);
        push_keyword_tags(&mut entry.tags, &text, ctx.xml.limits.max_tags);
        Ok(true)
    } else if local == "explicit" {
        let text = read_item_text(&mut ctx.xml, form);
        if !text.is_empty() {
            itunes_entry_meta(entry).explicit = parse_explicit(&text);
        }
        Ok(true)
    } else if local == "image" {
        if let Some(href) = non_blank_href(attrs) {
            let slot = &mut itunes_entry_meta(entry).image;
            store_image_href(slot, href, ctx.xml.limits.max_attribute_length);
        }
        if !form.is_empty() {
            skip_element(ctx.xml.reader, ctx.xml.buf, ctx.xml.limits, depth)?;
        }
        Ok(true)
    } else {
        Ok(parse_item_itunes_prose(ctx, local, entry, form)
            || parse_item_itunes_value(ctx, local, entry, form))
    }
}

/// Parses the item-level iTunes tags that may hold markup: title, subtitle, summary.
fn parse_item_itunes_prose(
    ctx: &mut EntryCtx,
    local: &str,
    entry: &mut Entry,
    form: ElementForm,
) -> bool {
    type Slot = fn(&mut ItunesEntryMeta) -> &mut Option<String>;
    let (field, slot): (EntryField, Slot) = match local {
        "title" => (EntryField::ItunesTitle, |meta| &mut meta.title),
        "subtitle" => (EntryField::ItunesSubtitle, |meta| &mut meta.subtitle),
        "summary" => (EntryField::ItunesSummary, |meta| &mut meta.summary),
        _ => return false,
    };
    let text = read_item_prose(&mut ctx.xml, form).into_string();
    if !text.is_empty() {
        match field {
            // Never promoted to a detail, so its base matters only to a link.
            EntryField::ItunesTitle => entry.bases.set(field, &text, ctx.base.base()),
            _ => entry.bases.record(field, ctx.base.base()),
        }
        *slot(itunes_entry_meta(entry)) = Some(text);
    }
    true
}

/// Parses the item-level iTunes tags stored as written: duration, episode, season,
/// episodeType.
fn parse_item_itunes_value(
    ctx: &mut EntryCtx,
    local: &str,
    entry: &mut Entry,
    form: ElementForm,
) -> bool {
    let field: fn(&mut ItunesEntryMeta) -> &mut Option<String> = match local {
        "duration" => |meta| &mut meta.duration,
        "episode" => |meta| &mut meta.episode,
        "season" => |meta| &mut meta.season,
        "episodeType" => |meta| &mut meta.episode_type,
        _ => return false,
    };
    let text = read_item_text(&mut ctx.xml, form);
    // An empty element must not create the iTunes block either.
    if !text.is_empty() {
        *field(itunes_entry_meta(entry)) = Some(text);
    }
    true
}

/// `Some` of `value` unless it is missing or blank.
fn non_blank(value: Option<&str>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty()).map(str::to_owned)
}

/// The subtitle, summary and image URL of an iTunes block that carry data.
struct Promotable {
    subtitle: Option<String>,
    summary: Option<String>,
    image: Option<String>,
}

impl Promotable {
    fn of(subtitle: Option<&str>, summary: Option<&str>, image: Option<&Url>) -> Self {
        Self {
            subtitle: non_blank(subtitle),
            summary: non_blank(summary),
            // A blank href is never stored, so an empty one was rejected and is promoted.
            image: image
                .map(Url::as_str)
                .filter(|url| url.is_empty() || !url.trim().is_empty())
                .map(str::to_owned),
        }
    }
}

/// Applies the iTunes promotion rules to feed-level fields.
///
/// Called once after the whole channel/feed was parsed, so the result does not depend
/// on where iTunes elements appear in the document. Blank iTunes values never override
/// valid data.
pub(super) fn apply_itunes_feed_promotions(feed: &mut FeedMeta) {
    let Some(itunes) = feed.itunes.as_deref() else {
        return;
    };
    let Promotable {
        subtitle,
        summary,
        image,
    } = Promotable::of(
        itunes.subtitle.as_deref(),
        itunes.summary.as_deref(),
        itunes.image.as_ref(),
    );
    let itunes_author = non_blank(itunes.author.as_deref());
    let owner = itunes.owner.clone();

    if let Some(s) = subtitle {
        let base = feed.bases.own(&FeedField::ItunesSubtitle);
        feed.set_subtitle(guessed_construct(s, base));
    }
    if let Some(s) = summary {
        let base = feed.bases.own(&FeedField::ItunesSummary);
        feed.set_summary(guessed_construct(s, base));
    }
    // itunes:image href always wins over RSS <image> (#287), unless it would blank it.
    if let Some(url) = image
        && !would_blank(&url, feed.image.as_ref().map(|i| i.url.as_str()))
    {
        feed.image = Some(Image::new(url.into()));
        feed.bases.clear(&FeedField::ImageTitle);
        feed.bases.clear(&FeedField::ImageDescription);
    }
    promote_owner(feed, owner.as_ref(), itunes_author.as_deref());
}

/// Fills `publisher_detail` and, when no native author exists, `author` from the owner.
///
/// Author priority (#297, #631): native author > `itunes:owner` name > `itunes:author`.
fn promote_owner(feed: &mut FeedMeta, owner: Option<&ItunesOwner>, itunes_author: Option<&str>) {
    let owner_name = owner
        .and_then(|o| o.name.as_deref())
        .filter(|n| !n.trim().is_empty());
    if feed.publisher_detail.is_none()
        && let Some(owner) = owner
    {
        feed.set_publisher(Person {
            name: owner.name.as_deref().map(Into::into),
            email: owner.email.as_deref().map(Email::new),
            uri: None,
            avatar: None,
            ..Person::default()
        });
    }
    if feed.author.is_some() {
        return;
    }
    let person = if let Some(name) = owner_name {
        // #317: `author` is name-only; `author_detail` keeps the email.
        let person = Person {
            name: Some(name.into()),
            email: owner.and_then(|o| o.email.as_deref()).map(Email::new),
            uri: None,
            avatar: None,
            ..Person::default()
        };
        feed.author.clone_from(&person.name);
        feed.author_detail = Some(person.clone());
        person
    } else if let Some(name) = itunes_author {
        let person = Person::from_name(name);
        feed.set_author(person.clone());
        person
    } else {
        return;
    };
    feed.authors.try_push_limited(person, usize::MAX);
}

/// Applies the iTunes promotion rules to entry-level fields.
///
/// Called once after the whole item/entry was parsed. `entry.subtitle` is iTunes-only
/// in RSS; `entry.summary` may already hold the native description.
pub(super) fn apply_itunes_entry_promotions(entry: &mut Entry) {
    let Some(itunes) = entry.itunes.as_deref() else {
        return;
    };
    let Promotable {
        subtitle,
        summary,
        image,
    } = Promotable::of(
        itunes.subtitle.as_deref(),
        itunes.summary.as_deref(),
        itunes.image.as_ref(),
    );

    if let Some(s) = subtitle {
        let base = entry.bases.own(&EntryField::ItunesSubtitle);
        entry.set_subtitle(guessed_construct(s, base));
    }
    if let Some(s) = summary {
        let base = entry.bases.own(&EntryField::ItunesSummary);
        entry.set_summary(guessed_construct(s, base));
    }
    if let Some(url) = image {
        entry.image = Some(Image::new(url.trim().into()));
    }
}

#[cfg(test)]
mod tests {
    use crate::types::TextConstruct;

    #[test]
    fn a_bad_itunes_image_does_not_blank_a_good_atom_one() -> crate::Result<()> {
        let images = r#"<itunes:image href="http://e.com/a.png"/>
            <itunes:image href="javascript:x"/>"#;
        let xml = format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"
            xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            {images}<entry>{images}</entry></feed>"#
        );
        let feed = crate::parse(xml.as_bytes())?;
        for image in [&feed.feed.image, &feed.entries[0].image] {
            let url = image.as_ref().map(|i| i.url.as_str());
            assert_eq!(url, Some("http://e.com/a.png"));
        }
        Ok(())
    }

    #[test]
    fn a_plain_promoted_value_reports_its_own_xml_base() -> crate::Result<()> {
        let texts = r#"<itunes:subtitle xml:base="http://sub.org/">plain</itunes:subtitle>
            <itunes:summary xml:base="http://sum.org/">plain</itunes:summary>"#;
        let xml = format!(
            r#"<rss version="2.0" xml:base="http://root.org/"
            xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <channel>{texts}<item>{texts}</item></channel></rss>"#
        );
        let feed = crate::parse(xml.as_bytes())?;
        let entry = &feed.entries[0];
        for (subtitle, summary) in [
            (&feed.feed.subtitle_detail, &feed.feed.summary_detail),
            (&entry.subtitle_detail, &entry.summary_detail),
        ] {
            let base = |detail: &Option<TextConstruct>| detail.as_ref()?.base.clone();
            assert_eq!(base(subtitle).as_deref(), Some("http://sub.org/"));
            assert_eq!(base(summary).as_deref(), Some("http://sum.org/"));
        }
        Ok(())
    }
}
