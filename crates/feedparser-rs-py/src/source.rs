//! Reading a document from an object with a `read` method.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyString};

use feedparser_rs::ParserLimits;

use crate::check_source_size;

const CHUNK_SIZE: usize = 64 * 1024;

/// What `read` returned: the two kinds of chunk never mix.
pub enum Document {
    Text(String),
    Bytes(Vec<u8>),
}

fn mixed_chunks() -> PyErr {
    PyTypeError::new_err("read() must return either str or bytes throughout")
}

impl Document {
    const fn len(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Bytes(bytes) => bytes.len(),
        }
    }

    /// The first chunk fixes the kind; returns `false` for an empty chunk.
    fn append(document: &mut Option<Self>, chunk: &Bound<'_, PyAny>) -> PyResult<bool> {
        if let Ok(text) = chunk.cast::<PyString>() {
            let text = text.to_str()?;
            match document.get_or_insert_with(|| Self::Text(String::new())) {
                Self::Text(all) => all.push_str(text),
                Self::Bytes(_) => return Err(mixed_chunks()),
            }
            return Ok(!text.is_empty());
        }
        let bytes = if let Ok(bytes) = chunk.cast::<PyBytes>() {
            bytes.as_bytes().to_vec()
        } else if let Ok(bytes) = chunk.cast::<PyByteArray>() {
            bytes.to_vec()
        } else {
            return Err(PyTypeError::new_err("read() must return str or bytes"));
        };
        match document.get_or_insert_with(|| Self::Bytes(Vec::new())) {
            Self::Bytes(all) => all.extend_from_slice(&bytes),
            Self::Text(_) => return Err(mixed_chunks()),
        }
        Ok(!bytes.is_empty())
    }
}

/// Retries `read()` after `read(size)` raised `error`, unless `error` came from inside `read`.
fn read_without_size<'py>(read: &Bound<'py, PyAny>, error: PyErr) -> PyResult<Bound<'py, PyAny>> {
    let inspect = read.py().import("inspect")?;
    // Some built-in callables have no signature to inspect.
    let Ok(signature) = inspect.call_method1("signature", (read,)) else {
        return read.call0().map_err(|_| error);
    };
    if signature.call_method1("bind", (CHUNK_SIZE,)).is_ok() {
        return Err(error);
    }
    read.call0()
}

/// Reads `source` to its end, stopping as soon as `max_feed_size_bytes` is exceeded.
///
/// A `read` that takes no size is called once, as Python feedparser does. The object is left open.
pub fn read_document(source: &Bound<'_, PyAny>, limits: &ParserLimits) -> PyResult<Document> {
    let py = source.py();
    let read = source.getattr("read")?;
    let mut document = None;
    loop {
        let read_so_far = document.as_ref().map_or(0, Document::len);
        let remaining = limits.max_feed_size_bytes.saturating_sub(read_so_far);
        let (chunk, sizeless) = match read.call1((CHUNK_SIZE.min(remaining.saturating_add(1)),)) {
            Ok(chunk) => (chunk, false),
            Err(e) if document.is_none() && e.is_instance_of::<PyTypeError>(py) => {
                (read_without_size(&read, e)?, true)
            }
            Err(e) => return Err(e),
        };
        // Rejects a chunk that ignored the size argument before it is copied; a `str` length
        // is a lower bound of its UTF-8 size, which the check after `append` settles.
        if let Ok(len) = chunk.len() {
            check_source_size(limits, read_so_far.saturating_add(len))?;
        }
        let more = Document::append(&mut document, &chunk)?;
        check_source_size(limits, document.as_ref().map_or(0, Document::len))?;
        if sizeless || !more {
            break;
        }
    }
    Ok(document.unwrap_or_else(|| Document::Bytes(Vec::new())))
}
