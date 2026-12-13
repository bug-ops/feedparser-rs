use feedparser_rs::ParsedFeed as CoreParsedFeed;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyAttributeError, PyKeyError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator};

use crate::pickle::restorer;

use super::common::dict_get;
use super::dict::DictLike;
use super::entry::PyEntry;
use super::feed_meta::PyFeedMeta;
use super::keys::ParsedFeedKey;

#[pyclass(name = "FeedParserDict", module = "feedparser_rs")]
pub struct PyParsedFeed {
    feed: Py<PyFeedMeta>,
    entries: Vec<Py<PyEntry>>,
    bozo: bool,
    bozo_exception: Option<String>,
    encoding: String,
    version: String,
    namespaces: Py<PyDict>,
    status: Option<u16>,
    href: Option<String>,
    etag: Option<String>,
    modified: Option<String>,
    #[cfg(feature = "http")]
    headers: Option<Py<PyDict>>,
}

impl PyParsedFeed {
    pub fn from_core(py: Python<'_>, core: CoreParsedFeed) -> PyResult<Self> {
        let feed = Py::new(py, PyFeedMeta::from_core(py, core.feed)?)?;

        let entries: PyResult<Vec<_>> = core
            .entries
            .into_iter()
            .map(|e| Py::new(py, PyEntry::from_core(py, e)?))
            .collect();

        let namespaces = PyDict::new(py);
        for (prefix, uri) in core.namespaces {
            namespaces.set_item(prefix, uri)?;
        }

        #[cfg(feature = "http")]
        let headers = if let Some(headers_map) = core.headers {
            let headers_dict = PyDict::new(py);
            for (key, value) in headers_map {
                headers_dict.set_item(key, value)?;
            }
            Some(headers_dict.unbind())
        } else {
            None
        };

        Ok(Self {
            feed,
            entries: entries?,
            bozo: core.bozo,
            bozo_exception: core.bozo_exception,
            encoding: core.encoding,
            version: core.version.to_string(),
            namespaces: namespaces.unbind(),
            status: core.status,
            href: core.href,
            etag: core.etag,
            modified: core.modified,
            #[cfg(feature = "http")]
            headers,
        })
    }
}

/// Top-level scalar fields in the pickle state, in the order of `PyParsedFeed`.
type Scalars = (
    bool,
    Option<String>,
    String,
    String,
    Option<u16>,
    Option<String>,
    Option<String>,
    Option<String>,
);

type ReduceArgs = (
    Py<PyFeedMeta>,
    Vec<Py<PyEntry>>,
    Py<PyDict>,
    Option<Py<PyDict>>,
    Scalars,
);

impl PyParsedFeed {
    /// Python object for `key`; an absent field is the Python `None`.
    fn value(&self, py: Python<'_>, key: ParsedFeedKey) -> PyResult<Py<PyAny>> {
        use ParsedFeedKey as K;
        match key {
            K::Feed => Ok(self.feed.clone_ref(py).into()),
            K::Entries => self.entries(py).into_py_any(py),
            K::Bozo => self.bozo.into_py_any(py),
            K::BozoException => self.bozo_exception().into_py_any(py),
            K::Encoding => self.encoding().into_py_any(py),
            K::Version => self.version().into_py_any(py),
            K::Namespaces => Ok(self.namespaces(py).into()),
            K::Status => self.status.into_py_any(py),
            K::Href => self.href().into_py_any(py),
            K::Etag => self.etag().into_py_any(py),
            K::Modified => self.modified().into_py_any(py),
            #[cfg(feature = "http")]
            K::Headers => self.headers(py).into_py_any(py),
            #[cfg(not(feature = "http"))]
            K::Headers => Ok(py.None()),
        }
    }
}

#[pymethods]
impl PyParsedFeed {
    #[getter]
    fn feed(&self, py: Python<'_>) -> Py<PyFeedMeta> {
        self.feed.clone_ref(py)
    }

    #[getter]
    fn entries(&self, py: Python<'_>) -> Vec<Py<PyEntry>> {
        self.entries.iter().map(|e| e.clone_ref(py)).collect()
    }

    #[getter]
    const fn bozo(&self) -> bool {
        self.bozo
    }

    #[getter]
    fn bozo_exception(&self) -> Option<&str> {
        self.bozo_exception.as_deref()
    }

    #[getter]
    fn encoding(&self) -> &str {
        &self.encoding
    }

    #[getter]
    fn version(&self) -> &str {
        &self.version
    }

    #[getter]
    fn namespaces(&self, py: Python<'_>) -> Py<PyDict> {
        self.namespaces.clone_ref(py)
    }

    #[getter]
    const fn status(&self) -> Option<u16> {
        self.status
    }

    #[getter]
    fn href(&self) -> Option<&str> {
        self.href.as_deref()
    }

    #[getter]
    fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }

    #[getter]
    fn modified(&self) -> Option<&str> {
        self.modified.as_deref()
    }

    #[cfg(feature = "http")]
    #[getter]
    fn headers(&self, py: Python<'_>) -> Option<Py<PyDict>> {
        self.headers.as_ref().map(|h| h.clone_ref(py))
    }

    /// Returns the value for `key` if present, otherwise returns `default` (None if omitted).
    ///
    /// Provides `dict.get()` compatibility for Python feedparser consumers.
    /// Unlike `__getitem__`, this method never raises `KeyError`.
    /// Returns `default` for both unknown keys and known keys whose value is None.
    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn __repr__(&self) -> String {
        format!(
            "FeedParserDict(version='{}', bozo={}, entries={})",
            self.version,
            self.bozo,
            self.entries.len()
        )
    }

    fn __str__(&self) -> String {
        self.__repr__()
    }

    /// Returns a list of field names whose values are not None.
    fn keys(&self, py: Python<'_>) -> PyResult<Vec<&'static str>> {
        self.field_names(py)
    }

    /// Returns a list of field values for all non-None fields.
    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.field_values(py)
    }

    /// Returns a list of `(key, value)` pairs for all non-None fields.
    fn items(&self, py: Python<'_>) -> PyResult<Vec<(&'static str, Py<PyAny>)>> {
        self.field_items(py)
    }

    fn __contains__(&self, key: &Bound<'_, PyAny>) -> bool {
        self.has_field(key)
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        self.iter_names(py)
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        Ok(self.field_names(py)?.len())
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<(Py<PyAny>, ReduceArgs)> {
        #[cfg(feature = "http")]
        let headers = self.headers(py);
        #[cfg(not(feature = "http"))]
        let headers = None;
        let scalars = (
            self.bozo,
            self.bozo_exception.clone(),
            self.encoding.clone(),
            self.version.clone(),
            self.status,
            self.href.clone(),
            self.etag.clone(),
            self.modified.clone(),
        );
        Ok((
            restorer(py, "_restore_result")?,
            (
                self.feed.clone_ref(py),
                self.entries(py),
                self.namespaces.clone_ref(py),
                headers,
                scalars,
            ),
        ))
    }

    /// Provides backward compatibility for deprecated Python feedparser container names.
    ///
    /// Maps old container names to their modern equivalents:
    /// - `channel` → `feed` (RSS uses <channel>, Atom uses <feed>)
    /// - `items` → `entries` (RSS uses <item>, Atom uses <entry>)
    ///
    /// This method is called by Python when normal attribute lookup fails.
    /// `items` itself is the mapping method, so only `d['items']` reaches the entries.
    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        match ParsedFeedKey::from_key(name) {
            Some(key @ (ParsedFeedKey::Feed | ParsedFeedKey::Entries)) => self.value(py, key),
            _ => Err(PyAttributeError::new_err(format!(
                "'FeedParserDict' object has no attribute '{name}'"
            ))),
        }
    }

    /// Provides dict-style access to fields for Python feedparser compatibility.
    ///
    /// Supports both modern field names and deprecated aliases:
    /// - `d['feed']` → feed metadata
    /// - `d['entries']` → list of entries
    /// - `d['channel']` → feed (deprecated alias)
    /// - `d['items']` → entries (deprecated alias)
    /// - `d['version']`, `d['bozo']`, etc. → top-level fields
    ///
    /// This method is called by Python when using dict-style access: `d[key]`.
    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        ParsedFeedKey::from_key(key)
            .ok_or_else(|| PyKeyError::new_err(format!("'{key}'")))
            .and_then(|key| self.value(py, key))
    }
}

impl DictLike for PyParsedFeed {
    fn field_names(&self, py: Python<'_>) -> PyResult<Vec<&'static str>> {
        let mut names = Vec::new();
        for &key in ParsedFeedKey::LISTED {
            if !self.value(py, key)?.is_none(py) {
                names.push(key.as_str());
            }
        }
        Ok(names)
    }

    fn lookup(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        self.__getitem__(py, key)
    }
}

/// Rebuilds a result from the state written by its `__reduce__`.
#[pyfunction]
#[pyo3(name = "_restore_result")]
pub fn restore_result(
    feed: Py<PyFeedMeta>,
    entries: Vec<Py<PyEntry>>,
    namespaces: Py<PyDict>,
    headers: Option<Py<PyDict>>,
    scalars: Scalars,
) -> PyParsedFeed {
    let (bozo, bozo_exception, encoding, version, status, href, etag, modified) = scalars;
    #[cfg(not(feature = "http"))]
    drop(headers);
    PyParsedFeed {
        feed,
        entries,
        bozo,
        bozo_exception,
        encoding,
        version,
        namespaces,
        status,
        href,
        etag,
        modified,
        #[cfg(feature = "http")]
        headers,
    }
}
