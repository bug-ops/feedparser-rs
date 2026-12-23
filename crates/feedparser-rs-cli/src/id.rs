//! Entry ids: a hash of what identifies an entry, so that no feed value reaches a command line.

use std::collections::HashMap;
use std::fmt;

use feedparser_rs::Entry;

use crate::text::body;

/// A generated entry id, printed as 16 lowercase hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryId(u64);

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// What identifies an entry: its source id, else its link, title and date, else its body.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key<'a> {
    Source(&'a str),
    Fields {
        link: &'a str,
        title: &'a str,
        published: &'a str,
    },
    Body(&'a str),
}

impl<'a> Key<'a> {
    fn of(entry: &'a Entry) -> Self {
        if let Some(id) = entry.id.as_deref().filter(|id| !id.is_empty()) {
            return Self::Source(id);
        }
        let link = entry.link.as_deref().unwrap_or_default();
        let title = entry.title.as_deref().unwrap_or_default();
        let published = entry.published_str.as_deref().unwrap_or_default();
        if link.is_empty() && title.is_empty() && published.is_empty() {
            Self::Body(body(entry).map_or("", |(value, _)| value))
        } else {
            Self::Fields {
                link,
                title,
                published,
            }
        }
    }

    fn hash_into(self, hash: &mut Fnv) {
        match self {
            Self::Source(id) => {
                hash.write(&[1]);
                hash.field(id);
            }
            Self::Fields {
                link,
                title,
                published,
            } => {
                hash.write(&[2]);
                hash.field(link);
                hash.field(title);
                hash.field(published);
            }
            Self::Body(value) => {
                hash.write(&[3]);
                hash.field(value);
            }
        }
    }
}

/// FNV-1a 64, written here because the value must not change between Rust releases.
struct Fnv(u64);

impl Fnv {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// The length goes first, so that two fields cannot be read as one.
    fn field(&mut self, value: &str) {
        self.write(&(value.len() as u64).to_le_bytes());
        self.write(value.as_bytes());
    }
}

/// The id of every entry, in order. Entries that share a key are told apart by their title, date
/// and body.
pub fn entry_ids(entries: &[Entry]) -> Vec<EntryId> {
    let mut uses: HashMap<Key<'_>, usize> = HashMap::with_capacity(entries.len());
    for entry in entries {
        *uses.entry(Key::of(entry)).or_default() += 1;
    }
    entries
        .iter()
        .map(|entry| {
            let key = Key::of(entry);
            let mut hash = Fnv::new();
            if uses.get(&key).is_some_and(|&count| count > 1) {
                hash.write(&[4]);
                key.hash_into(&mut hash);
                hash.field(entry.title.as_deref().unwrap_or_default());
                hash.field(entry.published_str.as_deref().unwrap_or_default());
                hash.field(body(entry).map_or("", |(value, _)| value));
            } else {
                key.hash_into(&mut hash);
            }
            EntryId(hash.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: Option<&str>, link: Option<&str>, title: Option<&str>) -> Entry {
        let mut entry = Entry::default();
        entry.id = id.map(Into::into);
        entry.link = link.map(String::from);
        entry.title = title.map(String::from);
        entry
    }

    fn ids(entries: &[Entry]) -> Vec<String> {
        entry_ids(entries).iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_hash_is_fnv_1a_64() {
        let mut hash = Fnv::new();
        assert_eq!(hash.0, 0xcbf2_9ce4_8422_2325);
        hash.write(b"a");
        assert_eq!(hash.0, 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn known_ids_are_pinned() {
        let entries = [
            entry(Some("g1"), Some("https://example.com/1"), None),
            entry(None, Some("https://example.com/1"), Some("T")),
        ];
        assert_eq!(ids(&entries), ["c7bf9deae7ebbfce", "703b256aa2c2d993"]);
    }

    #[test]
    fn ids_do_not_depend_on_order() {
        let a = entry(Some("a"), None, None);
        let b = entry(None, None, Some("b"));
        let mut backward = ids(&[b.clone(), a.clone()]);
        backward.reverse();
        assert_eq!(ids(&[a, b]), backward);
    }

    #[test]
    fn a_duplicated_source_id_is_split_by_content() {
        let one = entry(Some("dup"), None, Some("one"));
        let two = entry(Some("dup"), None, Some("two"));
        let both = ids(&[one.clone(), two]);
        assert_ne!(both[0], both[1]);
        assert_ne!(both[0], ids(std::slice::from_ref(&one))[0]);
        let same = ids(&[one.clone(), one]);
        assert_eq!(same[0], same[1]);
    }

    #[test]
    fn a_bare_entry_is_identified_by_its_body() {
        let mut first = Entry::default();
        first.summary = Some("first".to_string());
        let mut second = Entry::default();
        second.summary = Some("second".to_string());
        let both = ids(&[first, second]);
        assert_ne!(both[0], both[1]);
    }
}
