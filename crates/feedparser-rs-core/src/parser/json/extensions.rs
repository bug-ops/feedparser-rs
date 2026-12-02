//! Capture of `_`-prefixed extension members, bounded while the document streams.
//!
//! Scopes are the feed, each item, and each object of `authors[]`, `attachments[]` and
//! `hubs[]`; objects nested in other values are not scopes.
//! A scope keeps at most `max_json_extensions` values, and a value is built only while
//! its compact serialization fits in `max_text_length`, its weighted node count in
//! [`max_nodes`] and its estimated memory in the document's [`MemoryBudget`].
//! Dropping one never sets bozo.
//! Nesting is already bounded by `serde_json`'s 128-level recursion limit.

use super::project::{Key, Projection, Scalar, Skip, Walk};
use crate::ParserLimits;
use serde::Serialize;
use serde::de::{MapAccess, SeqAccess};
use serde_json::{Map, Value};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::ops::AddAssign;

const MIN_NODE_CAP: usize = 1024;
// Object members cost more than their value node; weights are in units of `size_of::<Value>()`.
/// The first member of an object allocates a whole B-tree leaf.
const FIRST_MEMBER_NODES: usize = 20;
/// Key and B-tree slot of every further member.
const MEMBER_NODES: usize = 4;
/// Slot of one extension in the map of its feed or item.
const SCOPE_ENTRY_NODES: usize = 8;

/// A parsed node costs far more than its serialized bytes, so the byte cap alone
/// would not bound memory.
fn max_nodes(max_text_length: usize) -> usize {
    MIN_NODE_CAP.max(max_text_length / size_of::<Value>())
}

/// Estimated bytes of memory held by captured values.
#[derive(Clone, Copy, Default)]
pub(super) struct Memory(usize);

impl Memory {
    pub(super) const fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl AddAssign for Memory {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}

/// What is left of `max_json_extension_memory_bytes` for one document. Values are
/// admitted in document order; a value that is discarded again gives its share back.
pub(super) struct MemoryBudget(Cell<usize>);

impl MemoryBudget {
    pub(super) const fn new(limits: &ParserLimits) -> Self {
        Self(Cell::new(limits.max_json_extension_memory_bytes))
    }

    const fn left(&self) -> Memory {
        Memory(self.0.get())
    }

    fn charge(&self, memory: Memory) {
        self.0.set(self.0.get().saturating_sub(memory.0));
    }

    pub(super) fn release(&self, memory: Memory) {
        self.0.set(self.0.get().saturating_add(memory.0));
    }
}

struct Kept {
    value: Value,
    memory: Memory,
}

/// The extensions of one feed or item scope; past the count cap the alphabetically
/// first keys survive.
#[derive(Default)]
pub(super) struct Extensions(BTreeMap<String, Kept>);

impl Extensions {
    /// Consumes the value of extension `key`, keeping it only within the caps.
    pub(super) fn read<'de, A: MapAccess<'de>>(
        &mut self,
        map: &mut A,
        key: String,
        limits: &ParserLimits,
        document: &MemoryBudget,
    ) -> Result<(), A::Error> {
        if !self.admits(&key, limits) {
            return map.next_value_seed(Walk(Skip));
        }
        // The last duplicate wins, so an earlier value goes even if this one is dropped.
        // Keys the count cap already rejected or evicted are not restored: that would mean
        // retaining every candidate value (#606).
        if let Some(replaced) = self.0.remove(&key) {
            document.release(replaced.memory);
        }
        // A full scope evicts its last key for this one, so that value's share is available.
        let mut available = document.left();
        if self.0.len() >= limits.max_json_extensions
            && let Some((_, last)) = self.0.last_key_value()
        {
            available += last.memory;
        }
        let mut budget = ValueBudget::new(limits.max_text_length, available);
        if !budget.take_scope_entry(&key) {
            return map.next_value_seed(Walk(Skip));
        }
        if let Some(value) = map.next_value_seed(Walk(Capture(&mut budget)))? {
            let memory = budget.used_since(available);
            self.0.insert(key, Kept { value, memory });
            if self.0.len() > limits.max_json_extensions
                && let Some((_, evicted)) = self.0.pop_last()
            {
                document.release(evicted.memory);
            }
            document.charge(memory);
        }
        Ok(())
    }

    fn admits(&self, key: &str, limits: &ParserLimits) -> bool {
        key.len() <= limits.max_text_length
            && (self.0.len() < limits.max_json_extensions
                || self
                    .0
                    .last_key_value()
                    .is_some_and(|(last, _)| key <= last.as_str()))
    }

    /// What these extensions hold of the document's budget.
    pub(super) fn memory(&self) -> Memory {
        let mut total = Memory::default();
        for kept in self.0.values() {
            total += kept.memory;
        }
        total
    }

    pub(super) fn into_map(self) -> HashMap<String, Value> {
        self.0
            .into_iter()
            .map(|(key, kept)| (key, kept.value))
            .collect()
    }
}

/// Compact JSON bytes, weighted nodes and document memory one value may still use;
/// once any of them is exceeded, no bytes are left.
struct ValueBudget {
    bytes: usize,
    nodes: usize,
    memory: usize,
}

impl ValueBudget {
    fn new(max_text_length: usize, available: Memory) -> Self {
        Self {
            bytes: max_text_length,
            nodes: max_nodes(max_text_length),
            memory: available.0,
        }
    }

    const fn used_since(&self, available: Memory) -> Memory {
        Memory(available.0 - self.memory)
    }

    /// Takes the memory of the key and its slot, which are outside the per-value caps.
    fn take_scope_entry(&mut self, key: &str) -> bool {
        let cost = key.len() + SCOPE_ENTRY_NODES * size_of::<Value>();
        let left = self.memory.checked_sub(cost);
        self.memory = left.unwrap_or(self.memory);
        left.is_some()
    }

    /// Takes serialized bytes, which are also retained as keys and strings.
    fn take(&mut self, bytes: usize) -> bool {
        let left = self
            .bytes
            .checked_sub(bytes)
            .zip(self.memory.checked_sub(bytes));
        match left {
            Some((bytes, memory)) => (self.bytes, self.memory) = (bytes, memory),
            None => self.bytes = 0,
        }
        left.is_some()
    }

    fn take_nodes(&mut self, nodes: usize) -> bool {
        let left = self
            .nodes
            .checked_sub(nodes)
            .zip(self.memory.checked_sub(nodes * size_of::<Value>()));
        match left {
            Some((nodes, memory)) => (self.nodes, self.memory) = (nodes, memory),
            None => self.bytes = 0,
        }
        left.is_some()
    }

    /// Takes the serialized size of a scalar or key without allocating.
    fn charge<T: Serialize + ?Sized>(&mut self, value: &T) -> bool {
        serde_json::to_writer(self, value).is_ok()
    }
}

impl io::Write for ValueBudget {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.take(buf.len()) {
            Ok(buf.len())
        } else {
            Err(io::Error::other("size limit exceeded"))
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Builds a value while it fits the budget, then only validates the rest (`None`).
/// Every occurrence of a duplicate nested key is charged.
struct Capture<'b>(&'b mut ValueBudget);

impl<'de> Projection<'de> for Capture<'_> {
    type Output = Option<Value>;

    fn scalar(self, scalar: Scalar<'_>) -> Option<Value> {
        let fits = self.0.take_nodes(1)
            && match scalar {
                Scalar::Str(v) => self.0.charge(v),
                other => self.0.charge(&Value::from(other)),
            };
        fits.then(|| scalar.into())
    }

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Option<Value>, A::Error> {
        if self.0.take_nodes(1) && self.0.take("[]".len()) {
            let mut items = Vec::new();
            loop {
                let Some(item) = seq.next_element_seed(Walk(Capture(&mut *self.0)))? else {
                    // The value is retained, so drop the growth slack.
                    items.shrink_to_fit();
                    return Ok(Some(Value::Array(items)));
                };
                let Some(item) = item else { break };
                if !items.is_empty() && !self.0.take(",".len()) {
                    break;
                }
                items.push(item);
            }
        }
        Skip.seq(seq).map(|()| None)
    }

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<Value>, A::Error> {
        if self.0.take_nodes(1) && self.0.take("{}".len()) {
            let mut object = Map::new();
            loop {
                let budget = &mut *self.0;
                let Some(key) = map.next_key_seed(Key(|key: &str| {
                    let (separators, nodes) = if object.is_empty() {
                        (":", FIRST_MEMBER_NODES)
                    } else {
                        (",:", MEMBER_NODES)
                    };
                    (budget.take_nodes(nodes)
                        && budget.take(separators.len())
                        && budget.charge(key))
                    .then(|| key.to_owned())
                }))?
                else {
                    return Ok(Some(Value::Object(object)));
                };
                let Some(key) = key else {
                    map.next_value_seed(Walk(Skip))?;
                    break;
                };
                let Some(value) = map.next_value_seed(Walk(Capture(&mut *self.0)))? else {
                    break;
                };
                object.insert(key, value);
            }
        }
        Skip.map(map).map(|()| None)
    }
}

#[cfg(test)]
mod tests {
    use super::super::project::project;
    use super::*;

    fn captured(document: &str, limits: &ParserLimits) -> HashMap<String, Value> {
        project(document.as_bytes(), limits)
            .map_or_default(|projected| projected.extensions.into_map())
    }

    #[test]
    fn size_cap_matches_the_compact_serialization() {
        let value = r#"{"a":[1,-2,3.5,true,null,"q\"\n"],"b":{},"c":[]}"#;
        let document = format!(r#"{{"_x": {value} }}"#);
        let limits = |max_text_length| ParserLimits {
            max_text_length,
            ..ParserLimits::default()
        };
        assert_eq!(captured(&document, &limits(value.len())).len(), 1);
        assert!(captured(&document, &limits(value.len() - 1)).is_empty());
    }

    #[test]
    fn node_cap_drops_dense_values_and_has_a_floor() {
        let document = |nodes: usize| format!(r#"{{"_x":[{}0]}}"#, "0,".repeat(nodes - 2));
        let floor = ParserLimits {
            max_text_length: 4096,
            ..ParserLimits::default()
        };
        assert_eq!(captured(&document(1024), &floor).len(), 1);
        assert!(captured(&document(1025), &floor).is_empty());

        let scaled = ParserLimits {
            max_text_length: 2000 * size_of::<Value>(),
            ..ParserLimits::default()
        };
        assert_eq!(captured(&document(2000), &scaled).len(), 1);
        assert!(captured(&document(2001), &scaled).is_empty());
    }

    #[test]
    fn count_cap_keeps_alphabetically_first_keys_within_the_size_cap() {
        let limits = ParserLimits {
            max_json_extensions: 2,
            max_text_length: 8,
            ..ParserLimits::default()
        };
        let extensions = captured(
            r#"{"_d":1,"_c":2,"_a":"too long to keep","_b":3,"_e":4,"_c":5}"#,
            &limits,
        );
        let mut keys: Vec<_> = extensions.iter().collect();
        keys.sort_by_key(|(key, _)| key.as_str());
        assert_eq!(
            keys,
            [(&"_b".to_owned(), &3.into()), (&"_c".to_owned(), &5.into())]
        );
    }

    fn budget(max_json_extension_memory_bytes: usize) -> ParserLimits {
        ParserLimits {
            max_json_extension_memory_bytes,
            ..ParserLimits::default()
        }
    }

    /// Estimated memory of a two-byte key holding a one-digit number.
    const NUMBER: usize = 2 + (SCOPE_ENTRY_NODES + 1) * size_of::<Value>() + 1;

    #[test]
    fn document_budget_is_shared_across_scopes_in_document_order() {
        let document = r#"{"items":[{"_a":1},{"_b":2},{"_c":3}],"_d":4}"#;
        let projected = project(document.as_bytes(), &budget(2 * NUMBER)).unwrap_or_default();
        let kept: Vec<_> = projected
            .entries
            .iter()
            .map(|entry| entry.json_extensions.len())
            .collect();
        assert_eq!(kept, [1, 1, 0]);
        assert!(projected.extensions.into_map().is_empty());
    }

    fn parse(document: &str, limits: &ParserLimits) -> crate::ParsedFeed {
        super::super::parse_json_feed_with_limits(document.as_bytes(), *limits).unwrap_or_default()
    }

    #[test]
    fn authors_attachments_and_hubs_keep_their_extensions() {
        let feed = parse(
            r#"{"version":"https://jsonfeed.org/version/1.1",
                "authors":[{"name":"a","_x":1,"plain":2}],
                "hubs":[{"url":"https://h","_hub":{"k":[true]}}],
                "items":[{"authors":[{"name":"b","_y":"v"}],
                          "attachments":[{"url":"https://a","_att":null}]}]}"#,
            &ParserLimits::default(),
        );
        assert_eq!(feed.feed.authors[0].json_extensions.len(), 1);
        assert_eq!(feed.feed.authors[0].json_extensions["_x"], 1);
        let hub = feed
            .feed
            .links
            .iter()
            .find(|l| l.rel.as_deref() == Some("hub"));
        assert_eq!(
            hub.map(|l| l.json_extensions["_hub"].clone()),
            Some(serde_json::json!({"k": [true]}))
        );
        let entry = &feed.entries[0];
        assert_eq!(entry.authors[0].json_extensions["_y"], "v");
        assert!(entry.enclosures[0].json_extensions["_att"].is_null());
    }

    #[test]
    fn nested_scopes_apply_the_count_cap_each() {
        let limits = ParserLimits {
            max_json_extensions: 1,
            ..ParserLimits::default()
        };
        let feed = parse(
            r#"{"version":"https://jsonfeed.org/version/1.1",
                "authors":[{"_b":1,"_a":2},{"_d":3,"_c":4}],"items":[]}"#,
            &limits,
        );
        let kept: Vec<_> = feed
            .feed
            .authors
            .iter()
            .map(|a| a.json_extensions.keys().cloned().collect::<Vec<_>>())
            .collect();
        assert_eq!(kept, [["_a"], ["_c"]]);
    }

    #[test]
    fn nested_extensions_share_the_document_budget_and_give_it_back() {
        // The first extension is held by an author that is dropped with its replaced `items`.
        let document = r#"{"version":"https://jsonfeed.org/version/1.1",
            "items":[{"authors":[{"_a":1}]}],"items":[],"_b":2,"_c":3}"#;
        let feed = parse(document, &budget(2 * NUMBER));
        assert_eq!(feed.feed.json_extensions.len(), 2);

        let over = r#"{"version":"https://jsonfeed.org/version/1.1",
            "authors":[{"_a":1},{"_b":2},{"_c":3}]}"#;
        let feed = parse(over, &budget(2 * NUMBER));
        let kept: usize = feed
            .feed
            .authors
            .iter()
            .map(|a| a.json_extensions.len())
            .sum();
        assert_eq!(kept, 2);
    }

    #[test]
    fn extensions_of_rejected_array_elements_give_their_budget_back() {
        let document = r#"{"version":"https://jsonfeed.org/version/1.1",
            "hubs":[{"_a":1,"url":""}],"_b":2,"_c":3}"#;
        let feed = parse(document, &budget(2 * NUMBER));
        assert_eq!(feed.feed.json_extensions.len(), 2);
    }

    #[test]
    fn discarded_values_give_their_budget_back() {
        for document in [
            // Duplicate key.
            r#"{"_b":1,"_b":2,"_c":3}"#,
            // Evicted by the count cap.
            r#"{"_d":1,"_b":2,"_c":3}"#,
            // Replaced `items`.
            r#"{"items":[{"_a":1},{"_a":1}],"items":[],"_b":2,"_c":3}"#,
        ] {
            let limits = ParserLimits {
                max_json_extensions: 2,
                ..budget(3 * NUMBER)
            };
            let extensions = captured(document, &limits);
            assert!(extensions.contains_key("_c"), "{document}: {extensions:?}");
            assert_eq!(extensions.len(), 2, "{document}");
        }
    }

    #[test]
    fn a_value_over_the_budget_does_not_block_a_smaller_later_one() {
        let document = format!(r#"{{"_a":"{}","_b":1}}"#, "y".repeat(1000));
        let extensions = captured(&document, &budget(2 * NUMBER));
        assert_eq!(extensions.keys().collect::<Vec<_>>(), ["_b"]);
    }

    #[test]
    fn eviction_by_the_count_cap_does_not_depend_on_the_budget() {
        let document = format!(r#"{{"_z":"{0}","_a":"{0}"}}"#, "y".repeat(200));
        for memory in [600, 100_000] {
            let limits = ParserLimits {
                max_json_extensions: 1,
                ..budget(memory)
            };
            let extensions = captured(&document, &limits);
            assert_eq!(extensions.keys().collect::<Vec<_>>(), ["_a"], "{memory}");
        }
    }

    #[test]
    fn object_members_weigh_more_than_array_elements() {
        let members: Vec<_> = (0..300).map(|i| format!(r#""k{i}":0"#)).collect();
        let document = format!(r#"{{"_x":{{{}}}}}"#, members.join(","));
        let floor = ParserLimits {
            max_text_length: 8192,
            ..ParserLimits::default()
        };
        assert!(captured(&document, &floor).is_empty());
        assert_eq!(captured(&document, &ParserLimits::default()).len(), 1);
    }

    #[test]
    fn oversized_values_are_still_validated() {
        let limits = ParserLimits {
            max_text_length: 4,
            ..ParserLimits::default()
        };
        for document in [
            r#"{"_x":[111111,"\ud800"]}"#,
            r#"{"_x":{"long key":1e400}}"#,
        ] {
            assert!(project(document.as_bytes(), &limits).is_err(), "{document}");
        }
    }
}
