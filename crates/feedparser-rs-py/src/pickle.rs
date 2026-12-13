//! Pickle and copy support: each class reduces to a module-level restore function.
//!
//! The state is only meaningful to the version of this package that wrote it.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};

/// Arguments of `Entry` and `FeedMeta` restore functions: core state and `json_extensions`.
pub type ReducedState = (Vec<u8>, Py<PyDict>);

/// Registers the restore functions, which `pickle` looks up by name.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(
        crate::types::parsed_feed::restore_result,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(crate::types::feed_meta::restore_feed, m)?)?;
    m.add_function(wrap_pyfunction!(crate::types::entry::restore_entry, m)?)
}

/// The restore function `name`, imported the way `pickle` will find it again.
pub fn restorer(py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
    Ok(py
        .import("feedparser_rs._feedparser_rs")?
        .getattr(name)?
        .unbind())
}

/// Serializes a core value for the pickle state.
pub fn encode<T: serde::Serialize>(value: &T) -> PyResult<Vec<u8>> {
    serde_json::to_vec(value)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("cannot pickle: {e}")))
}

/// Reads back what `encode` wrote.
pub fn decode<T: serde::de::DeserializeOwned>(state: &[u8]) -> PyResult<T> {
    serde_json::from_slice(state)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("cannot unpickle: {e}")))
}
