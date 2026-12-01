//! Capture of `_`-prefixed extension members, bounded while the document streams.
//!
//! A scope keeps at most `max_json_extensions` values, and a value is built only while
//! its compact serialization fits in `max_text_length` and its node count in
//! [`max_nodes`]. Dropping one never sets bozo.
//! Nesting is already bounded by `serde_json`'s 128-level recursion limit.

// TODO(#623): JSON Feed permits custom objects at any depth; only feed-root and item-root
// scopes are captured, not `authors[]`, `attachments[]` or `hubs[]` (MVP limitation).

use super::project::{Key, Projection, Scalar, Skip, Walk};
use crate::ParserLimits;
use serde::Serialize;
use serde::de::{MapAccess, SeqAccess};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io;

const MIN_NODE_CAP: usize = 1024;

/// A parsed node costs far more than its serialized bytes, so the byte cap alone
/// would not bound memory.
fn max_nodes(max_text_length: usize) -> usize {
    MIN_NODE_CAP.max(max_text_length / size_of::<Value>())
}

/// The extensions of one feed or item scope; past the count cap the alphabetically
/// first keys survive.
#[derive(Default)]
pub(super) struct Extensions(BTreeMap<String, Value>);

impl Extensions {
    /// Consumes the value of extension `key`, keeping it only within the caps.
    pub(super) fn read<'de, A: MapAccess<'de>>(
        &mut self,
        map: &mut A,
        key: String,
        limits: &ParserLimits,
    ) -> Result<(), A::Error> {
        if !self.admits(&key, limits) {
            return map.next_value_seed(Walk(Skip));
        }
        let mut budget = Budget::new(limits.max_text_length);
        match map.next_value_seed(Walk(Capture(&mut budget)))? {
            Some(value) => {
                self.0.insert(key, value);
                if self.0.len() > limits.max_json_extensions {
                    self.0.pop_last();
                }
            }
            // The last duplicate wins. Keys the count cap already rejected or evicted are not
            // restored: that would mean retaining every candidate value (#606).
            None => {
                self.0.remove(&key);
            }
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

    pub(super) fn into_map(self) -> HashMap<String, Value> {
        self.0.into_iter().collect()
    }
}

/// Compact JSON bytes and nodes one value may still use; once either is exceeded,
/// no bytes are left.
struct Budget {
    bytes: usize,
    nodes: usize,
}

impl Budget {
    fn new(max_text_length: usize) -> Self {
        Self {
            bytes: max_text_length,
            nodes: max_nodes(max_text_length),
        }
    }

    fn take(&mut self, bytes: usize) -> bool {
        let left = self.bytes.checked_sub(bytes);
        self.bytes = left.unwrap_or(0);
        left.is_some()
    }

    const fn take_node(&mut self) -> bool {
        let left = self.nodes.checked_sub(1);
        match left {
            Some(nodes) => self.nodes = nodes,
            None => self.bytes = 0,
        }
        left.is_some()
    }

    /// Takes the serialized size of a scalar or key without allocating.
    fn charge<T: Serialize + ?Sized>(&mut self, value: &T) -> bool {
        serde_json::to_writer(self, value).is_ok()
    }
}

impl io::Write for Budget {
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
struct Capture<'b>(&'b mut Budget);

impl<'de> Projection<'de> for Capture<'_> {
    type Output = Option<Value>;

    fn scalar(self, scalar: Scalar<'_>) -> Option<Value> {
        let fits = self.0.take_node()
            && match scalar {
                Scalar::Str(v) => self.0.charge(v),
                other => self.0.charge(&Value::from(other)),
            };
        fits.then(|| scalar.into())
    }

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Option<Value>, A::Error> {
        if self.0.take_node() && self.0.take("[]".len()) {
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
        if self.0.take_node() && self.0.take("{}".len()) {
            let mut object = Map::new();
            loop {
                let budget = &mut *self.0;
                let Some(key) = map.next_key_seed(Key(|key: &str| {
                    let separators = if object.is_empty() { ":" } else { ",:" };
                    (budget.take(separators.len()) && budget.charge(key)).then(|| key.to_owned())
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
