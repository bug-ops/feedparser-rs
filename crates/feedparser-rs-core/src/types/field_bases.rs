//! Base URLs of HTML values that have no detail construct to carry one.
//!
//! The parsers record them where a value is read, and the sanitizer joins the relative
//! links inside the value to them.

use std::collections::BTreeMap;

/// The HTML-bearing fields of an entry that have no detail construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryField {
    DcRights,
    MediaTitle,
    MediaDescription,
    ItunesTitle,
    ItunesSubtitle,
    ItunesSummary,
    SourceTitle,
    SourceRights,
}

/// The HTML-bearing fields of a feed that have no detail construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedField {
    DcRights,
    ImageTitle,
    ImageDescription,
    TextInputTitle,
    TextInputDescription,
    ItunesSubtitle,
    ItunesSummary,
}

/// The bases of the values of one entry or feed, at most one per field of `F`.
#[derive(Debug, Clone)]
pub struct FieldBases<F> {
    own: BTreeMap<F, String>,
    inherited: Option<String>,
}

impl<F> Default for FieldBases<F> {
    fn default() -> Self {
        Self {
            own: BTreeMap::new(),
            inherited: None,
        }
    }
}

impl<F: Ord> FieldBases<F> {
    /// Records `base` for the new `value` of `field`, dropping that of the value it replaces.
    pub fn set(&mut self, field: F, value: &str, base: Option<&str>) {
        // Only markup can hold a link.
        self.record(field, base.filter(|_| value.contains('<')));
    }

    /// [`Self::set`] for a value whose detail construct reports the base, link or not.
    pub fn record(&mut self, field: F, base: Option<&str>) {
        match base {
            Some(base) => {
                self.own.insert(field, base.to_owned());
            }
            None => self.clear(&field),
        }
    }

    /// Forgets the base of the value of `field`.
    pub fn clear(&mut self, field: &F) {
        self.own.remove(field);
    }

    /// Gives `base` to the values that record none, as their feed or entry does to its
    /// text constructs.
    pub fn inherit(&mut self, base: Option<&str>) {
        if self.inherited.is_none() {
            self.inherited = base.map(String::from);
        }
    }

    /// The base recorded where the value of `field` was read.
    pub fn own(&self, field: &F) -> Option<&str> {
        self.own.get(field).map(String::as_str)
    }

    /// [`Self::own`], or else the inherited base.
    pub fn get(&self, field: &F) -> Option<&str> {
        self.own(field).or(self.inherited.as_deref())
    }
}
