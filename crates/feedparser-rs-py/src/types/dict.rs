//! The read-only mapping protocol shared by the result, feed and entry classes.

use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList, PyString};

use super::common::dict_get;

/// A class whose fields can be read by name, as in Python feedparser's dictionaries.
///
/// Implementors define the listed names and the lookup; the rest of the protocol follows.
pub trait DictLike {
    /// Names reported by `keys()`: the canonical fields whose value is not `None`.
    fn field_names(&self, py: Python<'_>) -> PyResult<Vec<&'static str>>;

    /// `self[key]`: raises `KeyError` for an unknown name.
    fn lookup(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>>;

    /// Field values in the order of `field_names`.
    fn field_values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.field_names(py)?
            .into_iter()
            .map(|key| self.lookup(py, key))
            .collect()
    }

    /// `(name, value)` pairs in the order of `field_names`.
    fn field_items(&self, py: Python<'_>) -> PyResult<Vec<(&'static str, Py<PyAny>)>> {
        self.field_names(py)?
            .into_iter()
            .map(|key| Ok((key, self.lookup(py, key)?)))
            .collect()
    }

    /// `key in self`: true when `get(key)` would return a value.
    fn has_field(&self, key: &Bound<'_, PyAny>) -> bool {
        let py = key.py();
        key.cast::<PyString>()
            .ok()
            .and_then(|key| key.to_str().ok())
            .is_some_and(|key| !dict_get(py, self.lookup(py, key), None).is_none(py))
    }

    /// `iter(self)`: iterates over `field_names`.
    fn iter_names<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, self.field_names(py)?)?.try_iter()
    }
}
