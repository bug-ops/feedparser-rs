use feedparser_rs::FeedError;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

pub fn convert_feed_error(err: FeedError) -> PyErr {
    match err {
        FeedError::XmlError(msg) => PyValueError::new_err(format!("XML parse error: {msg}")),
        FeedError::IoError(msg) => PyRuntimeError::new_err(format!("I/O error: {msg}")),
        FeedError::InvalidFormat(msg) => {
            PyValueError::new_err(format!("Invalid feed format: {msg}"))
        }
        FeedError::EncodingError(msg) => PyValueError::new_err(format!("Encoding error: {msg}")),
        FeedError::Fetch(e) => crate::fetch_error::convert_fetch_error(&e),
        FeedError::Unknown(msg) => PyRuntimeError::new_err(format!("Unknown error: {msg}")),
        other => PyRuntimeError::new_err(other.to_string()),
    }
}

// Note: Error conversion is tested via Python integration tests (pytest)
// since PyErr.to_string() requires Python GIL to be initialized.
