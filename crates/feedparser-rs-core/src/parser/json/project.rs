//! Streaming projection of a JSON Feed document onto the members the parser reads.
//!
//! Every member is deserialized through `deserialize_any`, so the whole document is
//! validated exactly as a full [`Value`] deserialization would validate it (recursion
//! limit, surrogates, number range), but only the parts that are read are stored.
//! `serde::de::IgnoredAny` skips those checks, so it is used only for a numeric item `id`,
//! which is kept as written whatever its range.
//!
//! This is also where `max_text_length` applies to every copied string: free text is
//! truncated, while identifiers, URLs, dates and types are dropped.

use super::extensions::{Extensions, Memory, MemoryBudget};
use super::{hub_url, is_json_extension_key, link_member, parse_item};
use crate::{
    ParserLimits, parser::common::entry_capacity_hint, types::Entry, util::text::truncate_to_length,
};
use serde::Deserialize;
use serde::de::{
    DeserializeSeed, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use serde_json::{Map, Value, value::RawValue};
use std::fmt;

/// Longer than every known version URL, so a truncated one never matches by accident.
const MAX_VERSION_LEN: usize = 64;

/// Data retained from a JSON Feed document.
#[derive(Default)]
pub(super) struct Projected {
    /// Feed-level members the parser reads; `items` is never stored here.
    pub(super) fields: Map<String, Value>,
    /// Feed-level extension members.
    pub(super) extensions: Extensions,
    /// Entries of the last `items` member, without feed-level defaults applied.
    pub(super) entries: Vec<Entry>,
    /// Whether the last `items` member held more than `max_entries` elements.
    pub(super) entries_over_limit: bool,
    /// Whether an item `id` was present with a type that cannot be an identifier.
    pub(super) mistyped_item_id: bool,
    /// The error that ended the walk early; the members read before it are kept.
    pub(super) error: Option<serde_json::Error>,
    /// Share of the extension budget held by `entries`.
    entries_memory: Memory,
}

/// What reading any part of a document needs.
#[derive(Clone, Copy)]
struct Context<'a> {
    limits: &'a ParserLimits,
    entries_hint: usize,
    extension_memory: &'a MemoryBudget,
}

/// Reads `data`, keeping only what the parser uses. A non-object root yields no members.
///
/// A syntax or validation error stops the walk but keeps everything read before it
/// (feed members and the complete leading items); the error is stored in [`Projected::error`].
pub(super) fn project(data: &[u8], limits: &ParserLimits) -> Projected {
    let mut de = serde_json::Deserializer::from_slice(data);
    let extension_memory = MemoryBudget::new(limits);
    let context = Context {
        limits,
        entries_hint: entry_capacity_hint(data.len(), limits),
        extension_memory: &extension_memory,
    };
    let mut projected = Projected::default();
    let mut members = Members::default();
    let walked = Walk(Root {
        context,
        projected: &mut projected,
        members: &mut members,
    })
    .deserialize(&mut de)
    .and_then(|()| de.end());
    projected.fields = std::mem::take(&mut members.object);
    projected.error = walked.err();
    projected
}

/// A JSON scalar that has not been copied yet.
#[derive(Clone, Copy)]
pub(super) enum Scalar<'a> {
    Null,
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    Str(&'a str),
}

impl From<Scalar<'_>> for Value {
    fn from(scalar: Scalar<'_>) -> Self {
        match scalar {
            Scalar::Null => Self::Null,
            Scalar::Bool(v) => v.into(),
            Scalar::Signed(v) => v.into(),
            Scalar::Unsigned(v) => v.into(),
            Scalar::Float(v) => v.into(),
            Scalar::Str(v) => v.into(),
        }
    }
}

/// What to build from one JSON value. Every method defaults to validating and discarding.
pub(super) trait Projection<'de>: Sized {
    type Output: Default;

    fn scalar(self, _: Scalar<'_>) -> Self::Output {
        Self::Output::default()
    }

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Output, A::Error> {
        while seq.next_element_seed(Walk(Skip))?.is_some() {}
        Ok(Self::Output::default())
    }

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Output, A::Error> {
        while map.next_entry_seed(Walk(Skip), Walk(Skip))?.is_some() {}
        Ok(Self::Output::default())
    }
}

/// Drives a [`Projection`] as a serde seed and visitor.
pub(super) struct Walk<P>(pub(super) P);

impl<'de, P: Projection<'de>> DeserializeSeed<'de> for Walk<P> {
    type Value = P::Output;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<P::Output, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de, P: Projection<'de>> Visitor<'de> for Walk<P> {
    type Value = P::Output;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_unit<E>(self) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Null))
    }

    fn visit_bool<E>(self, v: bool) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Bool(v)))
    }

    fn visit_i64<E>(self, v: i64) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Signed(v)))
    }

    fn visit_u64<E>(self, v: u64) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Unsigned(v)))
    }

    fn visit_f64<E>(self, v: f64) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Float(v)))
    }

    fn visit_str<E>(self, v: &str) -> Result<P::Output, E> {
        Ok(self.0.scalar(Scalar::Str(v)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<P::Output, A::Error> {
        self.0.seq(seq)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<P::Output, A::Error> {
        self.0.map(map)
    }
}

/// Validates a value and retains nothing.
pub(super) struct Skip;

impl Projection<'_> for Skip {
    type Output = ();
}

/// Maps an object key through a closure, so unused keys are never allocated.
pub(super) struct Key<F>(pub(super) F);

impl<'de, T, F: FnOnce(&str) -> T> DeserializeSeed<'de> for Key<F> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<T, F: FnOnce(&str) -> T> Visitor<'_> for Key<F> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object key")
    }

    fn visit_str<E>(self, v: &str) -> Result<T, E> {
        Ok((self.0)(v))
    }
}

/// The JSON Feed objects whose members are read.
#[derive(Clone, Copy)]
enum ObjectKind {
    Feed,
    Item,
    Author,
    Attachment,
    Hub,
}

/// The JSON Feed arrays whose elements are read.
#[derive(Clone, Copy)]
enum ArrayKind {
    Tags,
    Attachments,
    Hubs,
    Authors,
}

/// Expected type of a read member; a value of any other type is stored as `null`.
#[derive(Clone, Copy)]
enum Shape {
    /// Free text, truncated past the length limit.
    Text,
    /// Identifier, URL, date, type or non-string scalar; dropped past the length limit.
    Token,
    /// An item `id`: a number is stored as the string of its literal, a container reads as
    /// an empty array so that it stays distinguishable from `null` and from an over-long
    /// value, which read as absent.
    Id,
    /// The feed `version`, exempt from the limit so a tight one cannot reject the feed.
    /// A container reads as an empty array, so that it stays distinguishable from `null`.
    Version,
    Object(ObjectKind),
    Array(ArrayKind),
}

impl Shape {
    /// The stored value of a container where this shape expects something else.
    const fn mistyped_container(self) -> Value {
        if matches!(self, Self::Version) {
            Value::Array(Vec::new())
        } else {
            Value::Null
        }
    }
}

/// How a read member is stored.
#[derive(Clone, Copy)]
enum Member {
    /// `_`-prefixed extension, captured by [`Extensions`].
    Extension,
    Typed(Shape),
}

impl ObjectKind {
    /// The members read by `parser/json.rs` and the `ParseFrom<&Value>` impls.
    fn member(self, key: &str) -> Option<Member> {
        let shape = match (self, key) {
            (_, key) if is_json_extension_key(key) => return Some(Member::Extension),
            (Self::Feed, "version") => Shape::Version,
            (Self::Feed, "title" | "description")
            | (Self::Item, "title" | "content_html" | "content_text" | "summary")
            | (Self::Author, "name")
            | (Self::Attachment, "title") => Shape::Text,
            (
                Self::Feed,
                "home_page_url" | "feed_url" | "icon" | "favicon" | "language" | "expired"
                | "next_url",
            )
            | (
                Self::Item,
                "url" | "external_url" | "image" | "banner_image" | "date_published"
                | "date_modified" | "language",
            )
            | (Self::Author, "url" | "avatar")
            | (Self::Attachment, "url" | "mime_type" | "size_in_bytes" | "duration_in_seconds")
            | (Self::Hub, "url" | "type") => Shape::Token,
            (Self::Item, "id") => Shape::Id,
            (Self::Feed | Self::Item, "authors") => Shape::Array(ArrayKind::Authors),
            (Self::Feed | Self::Item, "author") => Shape::Object(Self::Author),
            (Self::Feed, "hubs") => Shape::Array(ArrayKind::Hubs),
            (Self::Item, "attachments") => Shape::Array(ArrayKind::Attachments),
            (Self::Item, "tags") => Shape::Array(ArrayKind::Tags),
            _ => return None,
        };
        Some(Member::Typed(shape))
    }
}

impl ArrayKind {
    const fn element(self) -> Shape {
        match self {
            Self::Tags => Shape::Text,
            Self::Attachments => Shape::Object(ObjectKind::Attachment),
            Self::Hubs => Shape::Object(ObjectKind::Hub),
            Self::Authors => Shape::Object(ObjectKind::Author),
        }
    }

    const fn cap(self, limits: &ParserLimits) -> usize {
        match self {
            Self::Tags => limits.max_tags,
            Self::Attachments => limits.max_enclosures,
            Self::Hubs => limits.max_links_per_feed,
            Self::Authors => limits.max_authors,
        }
    }

    /// Whether the parser would use `element`; rejected elements do not count towards the cap.
    fn accepts(self, element: &Value) -> bool {
        match self {
            Self::Tags => element.is_string(),
            Self::Attachments => link_member(element, "url").is_some(),
            Self::Hubs => hub_url(element).is_some(),
            Self::Authors => element.is_object(),
        }
    }
}

/// What reading one object yields.
#[derive(Default)]
struct Read {
    /// The typed members.
    object: Map<String, Value>,
    /// The object's own `_`-prefixed members.
    extensions: Extensions,
    /// Share of the extension budget held by extensions nested in the typed members.
    nested: Memory,
}

impl Read {
    fn memory(&self) -> Memory {
        let mut total = self.nested;
        total += self.extensions.memory();
        total
    }
}

/// Typed members of one object. Only members that hold extension memory are tracked
/// (a handful at most), so that a duplicate key gives the replaced member's share back.
#[derive(Default)]
struct Members {
    object: Map<String, Value>,
    held: Vec<(String, Memory)>,
}

impl Members {
    /// `insert` keeps the last occurrence of a duplicate key.
    fn insert(&mut self, key: String, (value, memory): (Value, Memory), budget: &MemoryBudget) {
        if let Some(at) = self.held.iter().position(|(held, _)| *held == key) {
            budget.release(self.held.swap_remove(at).1);
        }
        if !memory.is_zero() {
            self.held.push((key.clone(), memory));
        }
        self.object.insert(key, value);
    }

    fn memory(&self) -> Memory {
        let mut total = Memory::default();
        for (_, memory) in &self.held {
            total += *memory;
        }
        total
    }
}

/// Reads an object of `kind`: its typed members and its extensions.
fn read_object<'de, A: MapAccess<'de>>(
    mut map: A,
    kind: ObjectKind,
    context: Context<'_>,
) -> Result<Read, A::Error> {
    let mut members = Members::default();
    let mut extensions = Extensions::default();
    while let Some(read) = map.next_key_seed(Key(|key: &str| {
        kind.member(key).map(|member| (key.to_owned(), member))
    }))? {
        match read {
            Some((key, Member::Typed(shape))) => {
                let field = map.next_value_seed(Field { shape, context })?;
                members.insert(key, field, context.extension_memory);
            }
            Some((key, Member::Extension)) => {
                extensions.read(&mut map, key, context.limits, context.extension_memory)?;
            }
            None => map.next_value_seed(Walk(Skip))?,
        }
    }
    let nested = members.memory();
    Ok(Read {
        object: members.object,
        extensions,
        nested,
    })
}

/// Builds the pruned [`Value`] of one member or array element.
#[derive(Clone, Copy)]
struct Field<'l> {
    shape: Shape,
    context: Context<'l>,
}

/// A pruned value and the extension budget held by everything nested in it.
type Pruned = (Value, Memory);

impl<'de> Projection<'de> for Field<'_> {
    type Output = Pruned;

    fn scalar(self, scalar: Scalar<'_>) -> Pruned {
        let max_len = self.context.limits.max_text_length;
        let value = match (self.shape, scalar) {
            (Shape::Object(_) | Shape::Array(_), _) => Value::Null,
            (Shape::Text, Scalar::Str(v)) => truncate_to_length(v, max_len).into(),
            (Shape::Token | Shape::Id, Scalar::Str(v)) if v.len() > max_len => Value::Null,
            (Shape::Version, Scalar::Str(v)) => truncate_to_length(v, MAX_VERSION_LEN).into(),
            _ => scalar.into(),
        };
        (value, Memory::default())
    }

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Pruned, A::Error> {
        let Shape::Array(kind) = self.shape else {
            return Skip
                .seq(seq)
                .map(|()| (self.shape.mistyped_container(), Memory::default()));
        };
        let element = Self {
            shape: kind.element(),
            ..self
        };
        let cap = kind.cap(self.context.limits);
        let mut kept = Vec::new();
        let mut memory = Memory::default();
        let mut has_named_author = false;
        while let Some((value, held)) = seq.next_element_seed(Walk(element))? {
            let budget = self.context.extension_memory;
            if !kind.accepts(&value) {
                budget.release(held);
                continue;
            }
            // The first named author becomes `author` even when it is past the cap.
            let named = matches!(kind, ArrayKind::Authors)
                && value.get("name").is_some_and(Value::is_string);
            if kept.len() < cap || (named && !has_named_author) {
                has_named_author |= named;
                memory += held;
                kept.push(value);
            } else {
                budget.release(held);
            }
        }
        Ok((Value::Array(kept), memory))
    }

    fn map<A: MapAccess<'de>>(self, map: A) -> Result<Pruned, A::Error> {
        let Shape::Object(kind) = self.shape else {
            return Skip
                .map(map)
                .map(|()| (self.shape.mistyped_container(), Memory::default()));
        };
        let read = read_object(map, kind, self.context)?;
        let memory = read.memory();
        let mut object = read.object;
        object.extend(read.extensions.into_map());
        Ok((Value::Object(object), memory))
    }
}

impl<'de> DeserializeSeed<'de> for Field<'_> {
    type Value = Pruned;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Pruned, D::Error> {
        if !matches!(self.shape, Shape::Id) {
            return Walk(self).deserialize(deserializer);
        }
        let raw = <&RawValue>::deserialize(deserializer)?;
        self.id(raw.get()).map_err(|e| {
            // The position is relative to the literal; the outer reader adds the real one.
            let message = e.to_string();
            D::Error::custom(message.split(" at line ").next().unwrap_or_default())
        })
    }
}

impl Field<'_> {
    /// Reads an item `id` from its source text, so that a number keeps its literal form.
    fn id(self, literal: &str) -> Result<Pruned, serde_json::Error> {
        let mut de = serde_json::Deserializer::from_str(literal);
        let value = match literal.as_bytes().first() {
            // Capturing the raw text does not validate it, so each branch reads it again.
            Some(b'-' | b'0'..=b'9') => {
                // Not `Skip`, which converts the number and rejects one outside `f64`.
                IgnoredAny::deserialize(&mut de)?;
                if literal.len() > self.context.limits.max_text_length {
                    Value::Null
                } else {
                    Value::String(literal.to_owned())
                }
            }
            Some(b'[' | b'{') => {
                Walk(Skip).deserialize(&mut de)?;
                Value::Array(Vec::new())
            }
            _ => return Walk(self).deserialize(&mut de),
        };
        Ok((value, Memory::default()))
    }
}

/// One element of `items`; anything but an object reads as an empty one.
#[derive(Clone, Copy)]
struct Item<'l>(Context<'l>);

impl<'de> Projection<'de> for Item<'_> {
    type Output = Read;

    fn map<A: MapAccess<'de>>(self, map: A) -> Result<Read, A::Error> {
        read_object(map, ObjectKind::Item, self.0)
    }
}

/// Converts `items` elements into entries one at a time.
struct Items<'a> {
    context: Context<'a>,
    projected: &'a mut Projected,
}

impl<'de> Projection<'de> for Items<'_> {
    type Output = ();

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let item = Item(self.context);
        let limits = self.context.limits;
        self.projected.entries.reserve(self.context.entries_hint);
        while self.projected.entries.len() < limits.max_entries {
            let Some(read) = seq.next_element_seed(Walk(item))? else {
                return Ok(());
            };
            self.projected.entries_memory += read.memory();
            let item = parse_item(
                &Value::Object(read.object),
                read.extensions.into_map(),
                limits,
            );
            self.projected.mistyped_item_id |= item.id_is_mistyped;
            self.projected.entries.push(item.entry);
        }
        while seq.next_element_seed(Walk(Skip))?.is_some() {
            self.projected.entries_over_limit = true;
        }
        Ok(())
    }
}

enum RootKey {
    Items,
    Member(String, Member),
    Unused,
}

/// Walks the feed object, writing into accumulators the caller owns so that an error
/// part-way through does not discard what was already read.
struct Root<'a> {
    context: Context<'a>,
    projected: &'a mut Projected,
    members: &'a mut Members,
}

impl<'de> Projection<'de> for Root<'_> {
    type Output = ();

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let Self {
            context,
            projected,
            members,
        } = self;
        while let Some(key) = map.next_key_seed(Key(|key: &str| {
            if key == "items" {
                return RootKey::Items;
            }
            ObjectKind::Feed
                .member(key)
                .map_or(RootKey::Unused, |member| {
                    RootKey::Member(key.to_owned(), member)
                })
        }))? {
            match key {
                RootKey::Items => {
                    // A later `items` replaces an earlier one.
                    projected.entries.clear();
                    projected.entries_over_limit = false;
                    projected.mistyped_item_id = false;
                    let replaced = std::mem::take(&mut projected.entries_memory);
                    context.extension_memory.release(replaced);
                    map.next_value_seed(Walk(Items { context, projected }))?;
                }
                RootKey::Member(key, Member::Typed(shape)) => {
                    let field = map.next_value_seed(Field { shape, context })?;
                    members.insert(key, field, context.extension_memory);
                }
                RootKey::Member(key, Member::Extension) => {
                    let memory = context.extension_memory;
                    projected
                        .extensions
                        .read(&mut map, key, context.limits, memory)?;
                }
                RootKey::Unused => map.next_value_seed(Walk(Skip))?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tight() -> ParserLimits {
        ParserLimits {
            max_entries: 1,
            max_authors: 1,
            max_tags: 1,
            max_enclosures: 1,
            max_links_per_feed: 1,
            ..ParserLimits::default()
        }
    }

    #[test]
    fn unread_and_mistyped_members_are_not_materialized() {
        let projected = project(
            br#"{"x":[1,2],"title":[1,2],"author":3,"hubs":{"url":"h"},"items":[]}"#,
            &ParserLimits::default(),
        );
        assert_eq!(
            Value::Object(projected.fields),
            json!({"title": null, "author": null, "hubs": null})
        );
    }

    #[test]
    fn arrays_are_filtered_and_capped_while_streaming() {
        let projected = project(
            br#"{"hubs":[1,{"url":""},{"url":"a","x":1},{"url":"b"}],
                "authors":[1,{},{},{"name":"late"},{"name":"later"}]}"#,
            &tight(),
        );
        assert_eq!(
            Value::Object(projected.fields),
            json!({"hubs": [{"url": "a"}], "authors": [{}, {"name": "late"}]})
        );
    }

    #[test]
    fn entries_past_the_limit_are_only_flagged() {
        let projected = project(br#"{"items":[{},{},{}]}"#, &tight());
        assert_eq!(projected.entries.len(), 1);
        assert!(projected.entries_over_limit);
    }

    #[test]
    fn skipped_values_are_still_validated() {
        let deep = format!(r#"{{"x":{}{}}}"#, "[".repeat(200), "]".repeat(200));
        for data in [
            r#"{"x":"\ud800"}"#,
            r#"{"x":1e400}"#,
            r#"{"title":["\ud800"]}"#,
            r#"{"items":[{},{"x":1e400}]}"#,
            r#"{"items":[]} x"#,
            deep.as_str(),
        ] {
            assert!(project(data.as_bytes(), &tight()).error.is_some(), "{data}");
        }
    }

    #[test]
    fn error_keeps_members_and_complete_items_read_before_it() {
        let projected = project(
            br#"{"title":"t","items":[{"id":"a"},{"id":"b"},{"id":"c","title":"#,
            &ParserLimits::default(),
        );
        assert!(projected.error.is_some());
        assert_eq!(projected.fields.get("title"), Some(&json!("t")));
        assert_eq!(projected.entries.len(), 2);
    }

    #[test]
    fn a_numeric_item_id_keeps_its_literal_within_the_length_limit() {
        let id = |data: &str, limits: &ParserLimits| {
            project(data.as_bytes(), limits)
                .entries
                .first()
                .and_then(|entry| entry.id.as_deref().map(str::to_owned))
        };
        let limits = ParserLimits {
            max_text_length: 4,
            ..ParserLimits::default()
        };
        assert_eq!(
            id(r#"{"items":[{"id":1.10}]}"#, &limits).as_deref(),
            Some("1.10")
        );
        for data in [
            r#"{"items":[{"id":12345}]}"#,
            r#"{"items":[{"id":"12345"}]}"#,
        ] {
            assert_eq!(id(data, &limits), None, "{data}");
            assert!(!project(data.as_bytes(), &limits).mistyped_item_id);
        }
    }

    #[test]
    fn an_item_id_is_validated_like_any_other_member() {
        for data in [
            r#"{"items":[{"id":"\ud800"}]}"#,
            r#"{"items":[{"id":[1e400]}]}"#,
        ] {
            let error = project(data.as_bytes(), &tight()).error;
            assert!(error.is_some_and(|e| e.column() > 16), "{data}");
        }
    }

    #[test]
    fn a_repeated_items_member_resets_the_mistyped_id_flag() {
        let limits = ParserLimits::default();
        let projected = project(br#"{"items":[{"id":true}],"items":[{"id":"a"}]}"#, &limits);
        assert!(!projected.mistyped_item_id);
        assert_eq!(projected.entries.len(), 1);
    }

    #[test]
    fn item_id_of_a_wrong_type_is_flagged() {
        let limits = ParserLimits::default();
        assert!(project(br#"{"items":[{"id":{}}]}"#, &limits).mistyped_item_id);
        assert!(!project(br#"{"items":[{"id":1},{"id":"a"},{}]}"#, &limits).mistyped_item_id);
    }
}
