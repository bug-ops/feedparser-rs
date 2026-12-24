//! Child objects that a parent builds on first access and then always hands out, so a change
//! made through one getter is visible through the next.

use std::collections::HashMap;

use pyo3::PyClass;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyDict;
use serde_json::Value;

use super::common::{PyLink, PyPerson, PyTextConstruct, json_extensions_to_py_dict};

/// A Python handle, or a container of them, that can take new references while attached.
pub trait CloneRef {
    /// The same objects behind new references.
    fn clone_ref(&self, py: Python<'_>) -> Self;
}

impl<T> CloneRef for Py<T> {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        Self::clone_ref(self, py)
    }
}

impl<T: CloneRef> CloneRef for Option<T> {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        self.as_ref().map(|value| value.clone_ref(py))
    }
}

impl<T: CloneRef> CloneRef for Vec<T> {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        self.iter().map(|value| value.clone_ref(py)).collect()
    }
}

/// A value built on first access; a clone shares the objects already built.
pub struct Cached<T>(PyOnceLock<T>);

impl<T: CloneRef> Cached<T> {
    /// A value that is not built yet.
    pub const fn new() -> Self {
        Self(PyOnceLock::new())
    }

    /// Holds what a pickle carried, or builds the value later.
    pub fn restored(py: Python<'_>, value: Option<T>) -> Self {
        let lock = PyOnceLock::new();
        if let Some(value) = value {
            lock.get_or_init(py, || value);
        }
        Self(lock)
    }

    /// The value, if it was built.
    pub fn materialized(&self, py: Python<'_>) -> Option<T> {
        self.0.get(py).map(|value| value.clone_ref(py))
    }

    fn get_or_try_init(&self, py: Python<'_>, build: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
        self.0
            .get_or_try_init(py, build)
            .map(|value| value.clone_ref(py))
    }
}

impl<T: CloneRef> Default for Cached<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: CloneRef> Clone for Cached<T> {
    fn clone(&self) -> Self {
        Python::attach(|py| Self::restored(py, self.materialized(py)))
    }
}

impl Cached<Py<PyDict>> {
    /// The `json_extensions` dict of a core value.
    pub fn extensions(
        &self,
        py: Python<'_>,
        extensions: &HashMap<String, Value>,
    ) -> PyResult<Py<PyDict>> {
        self.get_or_try_init(py, || json_extensions_to_py_dict(py, extensions))
    }
}

impl<T: PyClass + Into<PyClassInitializer<T>>> Cached<Vec<Py<T>>> {
    /// One object per core value.
    pub fn list<C: Clone>(
        &self,
        py: Python<'_>,
        items: &[C],
        wrap: fn(C) -> T,
    ) -> PyResult<Vec<Py<T>>> {
        self.get_or_try_init(py, || {
            items
                .iter()
                .map(|item| Py::new(py, wrap(item.clone())))
                .collect()
        })
    }
}

impl<T: PyClass + Into<PyClassInitializer<T>>> Cached<Option<Py<T>>> {
    /// The object for an optional core value.
    pub fn optional<C: Clone>(
        &self,
        py: Python<'_>,
        item: Option<&C>,
        wrap: fn(C) -> T,
    ) -> PyResult<Option<Py<T>>> {
        self.get_or_try_init(py, || {
            item.map(|item| Py::new(py, wrap(item.clone()))).transpose()
        })
    }
}

impl Cached<Option<Py<PyDict>>> {
    /// The dict for an optional core value.
    pub fn dict<C>(
        &self,
        py: Python<'_>,
        item: Option<&C>,
        build: fn(Python<'_>, &C) -> PyResult<Py<PyDict>>,
    ) -> PyResult<Option<Py<PyDict>>> {
        self.get_or_try_init(py, || item.map(|item| build(py, item)).transpose())
    }
}

/// The `*_detail` text objects of a feed or entry; immutable, so pickling rebuilds them.
#[derive(Clone, Default)]
pub struct TextDetails {
    pub title: Cached<Option<Py<PyTextConstruct>>>,
    pub subtitle: Cached<Option<Py<PyTextConstruct>>>,
    pub summary: Cached<Option<Py<PyTextConstruct>>>,
    pub rights: Cached<Option<Py<PyTextConstruct>>>,
}

/// The links and persons of a feed or entry, which carry a `json_extensions` dict.
#[derive(Clone, Default)]
pub struct PeopleAndLinks {
    pub links: Cached<Vec<Py<PyLink>>>,
    pub authors: Cached<Vec<Py<PyPerson>>>,
    pub contributors: Cached<Vec<Py<PyPerson>>>,
    pub author_detail: Cached<Option<Py<PyPerson>>>,
    pub publisher_detail: Cached<Option<Py<PyPerson>>>,
}

/// Pickle state of [`PeopleAndLinks`]: the objects already built, so their edits travel.
pub type PeopleAndLinksState = (
    Option<Vec<Py<PyLink>>>,
    Option<Vec<Py<PyPerson>>>,
    Option<Vec<Py<PyPerson>>>,
    Option<Option<Py<PyPerson>>>,
    Option<Option<Py<PyPerson>>>,
);

impl PeopleAndLinks {
    /// What `__reduce__` stores.
    pub fn state(&self, py: Python<'_>) -> PeopleAndLinksState {
        (
            self.links.materialized(py),
            self.authors.materialized(py),
            self.contributors.materialized(py),
            self.author_detail.materialized(py),
            self.publisher_detail.materialized(py),
        )
    }

    /// Rebuilds the caches from a pickle.
    pub fn restored(py: Python<'_>, state: PeopleAndLinksState) -> Self {
        let (links, authors, contributors, author_detail, publisher_detail) = state;
        Self {
            links: Cached::restored(py, links),
            authors: Cached::restored(py, authors),
            contributors: Cached::restored(py, contributors),
            author_detail: Cached::restored(py, author_detail),
            publisher_detail: Cached::restored(py, publisher_detail),
        }
    }
}
