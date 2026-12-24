use super::cached::Cached;
use super::datetime::{optional_datetime_to_struct_time, timestamp_to_rfc3339};
use crate::pickle::{ReducedLinked, ReducedNested, decode, reduce_linked, reduce_nested};
use feedparser_rs::{
    Cloud as CoreCloud, Content as CoreContent, Enclosure as CoreEnclosure,
    Generator as CoreGenerator, Image as CoreImage, Link as CoreLink, Person as CorePerson,
    Source as CoreSource, Tag as CoreTag, TextConstruct as CoreTextConstruct,
    TextInput as CoreTextInput, TextType,
};
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use serde_json::Value;

/// Recursively converts a [`serde_json::Value`] into the equivalent native Python
/// object (`None`/`bool`/`int`/`float`/`str`/`list`/`dict`).
///
/// Recursion depth is bounded by `serde_json`'s own 128-level recursion limit
/// enforced during the initial deserialization of the feed, so this cannot
/// stack-overflow on adversarial input.
pub fn json_value_to_py(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    match value {
        Value::Null => Ok(py.None()),
        Value::Bool(b) => Ok(b.into_pyobject(py)?.to_owned().into_any().unbind()),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i.into_pyobject(py)?.into_any().unbind())
            } else if let Some(f) = n.as_f64() {
                Ok(f.into_pyobject(py)?.into_any().unbind())
            } else {
                Ok(py.None())
            }
        }
        Value::String(s) => Ok(s.into_pyobject(py)?.into_any().unbind()),
        Value::Array(items) => {
            let list = items
                .iter()
                .map(|v| json_value_to_py(py, v))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(PyList::new(py, list)?.into_any().unbind())
        }
        Value::Object(map) => {
            let dict = PyDict::new(py);
            for (key, v) in map {
                dict.set_item(key, json_value_to_py(py, v)?)?;
            }
            Ok(dict.into_any().unbind())
        }
    }
}

/// Converts a JSON Feed extension capture map (`_key -> raw JSON value`)
/// into a `Py<PyDict>` — see [`json_value_to_py`] for
/// the per-value conversion rules.
pub fn json_extensions_to_py_dict(
    py: Python<'_>,
    extensions: &std::collections::HashMap<String, Value>,
) -> PyResult<Py<PyDict>> {
    let dict = PyDict::new(py);
    for (key, value) in extensions {
        dict.set_item(key, json_value_to_py(py, value)?)?;
    }
    Ok(dict.unbind())
}

/// `dict.get()` semantics: `default` for a missing key or a `None` value.
pub fn dict_get(
    py: Python<'_>,
    value: PyResult<Py<PyAny>>,
    default: Option<Py<PyAny>>,
) -> Py<PyAny> {
    match value {
        Ok(v) if !v.is_none(py) => v,
        Ok(_) | Err(_) => default.unwrap_or_else(|| py.None()),
    }
}

#[pyclass(name = "TextConstruct", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyTextConstruct {
    inner: CoreTextConstruct,
}

impl PyTextConstruct {
    pub const fn from_core(core: CoreTextConstruct) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyTextConstruct {
    #[getter]
    fn value(&self) -> &str {
        &self.inner.value
    }

    #[getter]
    #[pyo3(name = "type")]
    const fn content_type(&self) -> &str {
        match self.inner.content_type {
            TextType::Text => "text/plain",
            TextType::Html => "text/html",
            TextType::Xhtml => "application/xhtml+xml",
        }
    }

    #[getter]
    fn language(&self) -> Option<&str> {
        self.inner.language.as_deref()
    }

    #[getter]
    fn base(&self) -> Option<&str> {
        self.inner.base.as_deref()
    }

    fn __repr__(&self) -> String {
        format!(
            "TextConstruct(type='{}', value='{}')",
            self.content_type(),
            self.inner.value.chars().take(50).collect::<String>()
        )
    }

    fn __getitem__(&self, key: &str) -> PyResult<Option<String>> {
        match key {
            "value" => Ok(Some(self.inner.value.clone())),
            "type" => Ok(Some(self.content_type().to_owned())),
            "language" => Ok(self.inner.language.as_deref().map(str::to_owned)),
            "base" => Ok(self.inner.base.as_deref().map(str::to_owned)),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(key, "value" | "type" | "language" | "base")
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, key: &str, default: Option<String>) -> Option<String> {
        match self.__getitem__(key) {
            Ok(v) => v.or(default),
            Err(_) => default,
        }
    }

    fn keys(&self) -> Vec<&'static str> {
        vec!["value", "type", "language", "base"]
    }

    fn values(&self) -> Vec<Option<String>> {
        vec![
            Some(self.inner.value.clone()),
            Some(self.content_type().to_owned()),
            self.inner.language.as_deref().map(str::to_owned),
            self.inner.base.as_deref().map(str::to_owned),
        ]
    }

    fn items(&self) -> Vec<(String, Option<String>)> {
        self.keys()
            .into_iter()
            .zip(self.values())
            .map(|(k, v)| (k.to_string(), v))
            .collect()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

#[pyclass(name = "Link", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyLink {
    inner: CoreLink,
    json_extensions: Cached<Py<PyDict>>,
}

impl PyLink {
    pub const fn from_core(core: CoreLink) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::new(),
        }
    }

    pub fn restore(py: Python<'_>, core: CoreLink, json_extensions: Option<Py<PyDict>>) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::restored(py, json_extensions),
        }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyLink {
    #[getter]
    fn href(&self) -> &str {
        &self.inner.href
    }

    #[getter]
    fn rel(&self) -> Option<&str> {
        self.inner.rel.as_deref()
    }

    #[getter]
    #[pyo3(name = "type")]
    fn link_type(&self) -> Option<&str> {
        self.inner.link_type.as_deref()
    }

    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    #[getter]
    fn length(&self) -> Option<&str> {
        self.inner.length.as_deref()
    }

    #[getter]
    fn hreflang(&self) -> Option<&str> {
        self.inner.hreflang.as_deref()
    }

    #[getter]
    const fn thr_count(&self) -> Option<u32> {
        self.inner.thr_count
    }

    #[getter]
    fn thr_updated(&self) -> Option<String> {
        self.inner.thr_updated.map(timestamp_to_rfc3339)
    }

    #[getter]
    fn thr_updated_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.thr_updated)
    }

    fn __repr__(&self) -> String {
        format!(
            "Link(href='{}', rel='{}')",
            self.inner.href,
            self.inner.rel.as_deref().unwrap_or("alternate")
        )
    }

    /// JSON Feed `_`-prefixed extension keys captured on this `hubs[]` entry
    /// (always empty for XML feeds).
    #[getter]
    fn json_extensions(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        self.json_extensions
            .extensions(py, &self.inner.json_extensions)
    }

    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        match key {
            "href" => self.inner.href.as_str().into_py_any(py),
            "rel" => self.inner.rel.as_deref().into_py_any(py),
            "type" => self.inner.link_type.as_deref().into_py_any(py),
            "title" => self.inner.title.as_deref().into_py_any(py),
            "hreflang" => self.inner.hreflang.as_deref().into_py_any(py),
            "json_extensions" => self.json_extensions(py)?.into_py_any(py),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(
            key,
            "href" | "rel" | "type" | "title" | "hreflang" | "json_extensions"
        )
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn keys(&self) -> Vec<&'static str> {
        vec![
            "href",
            "rel",
            "type",
            "title",
            "hreflang",
            "json_extensions",
        ]
    }

    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.keys()
            .into_iter()
            .map(|key| self.__getitem__(py, key))
            .collect()
    }

    fn items(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.keys()
            .into_iter()
            .map(|key| Ok((key.to_string(), self.__getitem__(py, key)?)))
            .collect()
    }

    /// `copy.copy`: the copy shares `json_extensions`, whether it was read before or not.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.json_extensions(py)?;
        Ok(self.clone())
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, self.json_extensions.materialized(py))
    }
}

#[pyclass(name = "Person", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyPerson {
    inner: CorePerson,
    json_extensions: Cached<Py<PyDict>>,
}

impl PyPerson {
    pub const fn from_core(core: CorePerson) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::new(),
        }
    }

    pub fn restore(py: Python<'_>, core: CorePerson, json_extensions: Option<Py<PyDict>>) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::restored(py, json_extensions),
        }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyPerson {
    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name.as_deref()
    }

    #[getter]
    fn email(&self) -> Option<&str> {
        self.inner.email.as_deref()
    }

    #[getter]
    fn href(&self) -> Option<&str> {
        self.inner.uri.as_deref()
    }

    #[getter]
    fn avatar(&self) -> Option<&str> {
        self.inner.avatar.as_deref()
    }

    /// JSON Feed `_`-prefixed extension keys captured on this `authors[]` entry
    /// (always empty for XML feeds).
    #[getter]
    fn json_extensions(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        self.json_extensions
            .extensions(py, &self.inner.json_extensions)
    }

    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        match key {
            "name" => self.inner.name.as_deref().into_py_any(py),
            "email" => self.inner.email.as_deref().into_py_any(py),
            "href" => self.inner.uri.as_deref().into_py_any(py),
            "avatar" => self.inner.avatar.as_deref().into_py_any(py),
            "json_extensions" => self.json_extensions(py)?.into_py_any(py),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(
            key,
            "name" | "email" | "href" | "avatar" | "json_extensions"
        )
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn keys(&self) -> Vec<&'static str> {
        vec!["name", "email", "href", "avatar", "json_extensions"]
    }

    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.keys()
            .into_iter()
            .map(|key| self.__getitem__(py, key))
            .collect()
    }

    fn items(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.keys()
            .into_iter()
            .map(|key| Ok((key.to_string(), self.__getitem__(py, key)?)))
            .collect()
    }

    fn __repr__(&self) -> String {
        match (&self.inner.name, &self.inner.email) {
            (Some(name), _) => format!("Person(name='{name}')"),
            (None, Some(email)) => format!("Person(email='{email}')"),
            (None, None) => "Person()".to_string(),
        }
    }

    /// `copy.copy`: the copy shares `json_extensions`, whether it was read before or not.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.json_extensions(py)?;
        Ok(self.clone())
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, self.json_extensions.materialized(py))
    }
}

#[pyclass(name = "Tag", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyTag {
    inner: CoreTag,
}

impl PyTag {
    pub const fn from_core(core: CoreTag) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyTag {
    #[getter]
    fn term(&self) -> &str {
        &self.inner.term
    }

    #[getter]
    fn scheme(&self) -> Option<&str> {
        self.inner.scheme.as_deref()
    }

    #[getter]
    fn label(&self) -> Option<&str> {
        self.inner.label.as_deref()
    }

    fn __repr__(&self) -> String {
        format!("Tag(term='{}')", self.inner.term)
    }

    fn __getitem__(&self, key: &str) -> PyResult<Option<String>> {
        match key {
            "term" => Ok(Some(self.inner.term.to_string())),
            "scheme" => Ok(self.inner.scheme.as_deref().map(str::to_owned)),
            "label" => Ok(self.inner.label.as_deref().map(str::to_owned)),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(key, "term" | "scheme" | "label")
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, key: &str, default: Option<String>) -> Option<String> {
        match self.__getitem__(key) {
            Ok(v) => v.or(default),
            Err(_) => default,
        }
    }

    fn keys(&self) -> Vec<&'static str> {
        vec!["term", "scheme", "label"]
    }

    fn values(&self) -> Vec<Option<String>> {
        vec![
            Some(self.inner.term.to_string()),
            self.inner.scheme.as_deref().map(str::to_owned),
            self.inner.label.as_deref().map(str::to_owned),
        ]
    }

    fn items(&self) -> Vec<(String, Option<String>)> {
        self.keys()
            .into_iter()
            .zip(self.values())
            .map(|(k, v)| (k.to_string(), v))
            .collect()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

#[pyclass(name = "Image", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyImage {
    inner: CoreImage,
    links: Cached<Vec<Py<PyLink>>>,
}

impl PyImage {
    pub const fn from_core(core: CoreImage) -> Self {
        Self {
            inner: core,
            links: Cached::new(),
        }
    }
}

/// Rebuilds an image from the state written by its `__reduce__`.
#[pyfunction]
#[pyo3(name = "_restore_image")]
pub fn restore_image(
    py: Python<'_>,
    state: &[u8],
    links: Option<Vec<Py<PyLink>>>,
) -> PyResult<PyImage> {
    Ok(PyImage {
        inner: decode(state)?,
        links: Cached::restored(py, links),
    })
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyImage {
    #[getter]
    fn href(&self) -> &str {
        &self.inner.url
    }

    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    #[getter]
    fn link(&self) -> Option<&str> {
        self.inner.link.as_deref()
    }

    #[getter]
    const fn width(&self) -> Option<u32> {
        self.inner.width
    }

    #[getter]
    const fn height(&self) -> Option<u32> {
        self.inner.height
    }

    #[getter]
    fn url(&self) -> &str {
        &self.inner.url
    }

    #[getter]
    fn description(&self) -> Option<&str> {
        self.inner.description.as_deref()
    }

    #[getter]
    fn subtitle(&self) -> Option<&str> {
        self.inner.description.as_deref()
    }

    #[getter]
    fn subtitle_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let Some(desc) = self.inner.description.as_deref() else {
            return Ok(None);
        };
        let tc = PyTextConstruct::from_core(CoreTextConstruct::text(desc));
        Ok(Some(tc.into_pyobject(py)?.into_any().unbind()))
    }

    #[getter]
    fn title_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let Some(title) = self.inner.title.as_deref() else {
            return Ok(None);
        };
        let tc = PyTextConstruct::from_core(CoreTextConstruct::text(title));
        Ok(Some(tc.into_pyobject(py)?.into_any().unbind()))
    }

    #[getter]
    fn links(&self, py: Python<'_>) -> PyResult<Vec<Py<PyLink>>> {
        let link = CoreLink::alternate(self.inner.url.clone());
        self.links.list(py, &[link], PyLink::from_core)
    }

    fn __repr__(&self) -> String {
        format!("Image(href='{}')", self.inner.url)
    }

    /// Equal to a `dict` holding the same non-empty fields, like feedparser's image dicts.
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let expected = PyDict::new(other.py());
        let href: &str = &self.inner.url;
        expected.set_item("href", href)?;
        for (name, value) in [
            ("title", self.inner.title.as_deref()),
            ("link", self.inner.link.as_deref()),
            ("description", self.inner.description.as_deref()),
        ] {
            if let Some(value) = value {
                expected.set_item(name, value)?;
            }
        }
        for (name, value) in [("width", self.inner.width), ("height", self.inner.height)] {
            if let Some(value) = value {
                expected.set_item(name, value)?;
            }
        }
        other.eq(expected)
    }

    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        match key {
            "href" | "url" => self.inner.url.as_str().into_py_any(py),
            "title" => self.inner.title.as_deref().into_py_any(py),
            "link" => self.inner.link.as_deref().into_py_any(py),
            "description" | "subtitle" => self.inner.description.as_deref().into_py_any(py),
            "width" => self.inner.width.map(|v| v.to_string()).into_py_any(py),
            "height" => self.inner.height.map(|v| v.to_string()).into_py_any(py),
            "links" => self.links(py)?.into_py_any(py),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(
            key,
            "href" | "title" | "link" | "description" | "width" | "height" | "links"
        )
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn keys(&self) -> Vec<&'static str> {
        vec![
            "href",
            "title",
            "link",
            "description",
            "width",
            "height",
            "links",
        ]
    }

    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.keys()
            .into_iter()
            .map(|key| self.__getitem__(py, key))
            .collect()
    }

    fn items(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.keys()
            .into_iter()
            .map(|key| Ok((key.to_string(), self.__getitem__(py, key)?)))
            .collect()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedLinked> {
        reduce_linked(
            py,
            "_restore_image",
            &self.inner,
            self.links.materialized(py),
        )
    }

    /// `copy.copy`: the copy shares the links, whether they were read before or not.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.links(py)?;
        Ok(self.clone())
    }
}

#[pyclass(name = "Enclosure", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyEnclosure {
    inner: CoreEnclosure,
    json_extensions: Cached<Py<PyDict>>,
}

impl PyEnclosure {
    pub const fn from_core(core: CoreEnclosure) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::new(),
        }
    }

    pub fn restore(
        py: Python<'_>,
        core: CoreEnclosure,
        json_extensions: Option<Py<PyDict>>,
    ) -> Self {
        Self {
            inner: core,
            json_extensions: Cached::restored(py, json_extensions),
        }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyEnclosure {
    #[getter]
    fn href(&self) -> &str {
        &self.inner.url
    }

    #[getter]
    fn length(&self) -> Option<&str> {
        self.inner.length.as_deref()
    }

    #[getter]
    #[pyo3(name = "type")]
    fn enclosure_type(&self) -> Option<&str> {
        self.inner.enclosure_type.as_deref()
    }

    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    #[getter]
    fn duration(&self) -> Option<&str> {
        self.inner.duration.as_deref()
    }

    fn __repr__(&self) -> String {
        format!(
            "Enclosure(href='{}', type='{}')",
            self.inner.url,
            self.inner.enclosure_type.as_deref().unwrap_or("unknown")
        )
    }

    /// JSON Feed `_`-prefixed extension keys captured on this `attachments[]`
    /// entry (always empty for XML feeds).
    #[getter]
    fn json_extensions(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        self.json_extensions
            .extensions(py, &self.inner.json_extensions)
    }

    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        match key {
            "href" => self.inner.url.as_str().into_py_any(py),
            "type" => self.inner.enclosure_type.as_deref().into_py_any(py),
            "length" => self.inner.length.as_deref().into_py_any(py),
            "title" => self.inner.title.as_deref().into_py_any(py),
            "duration" => self.inner.duration.as_deref().into_py_any(py),
            "json_extensions" => self.json_extensions(py)?.into_py_any(py),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(
            key,
            "href" | "type" | "length" | "title" | "duration" | "json_extensions"
        )
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn keys(&self) -> Vec<&'static str> {
        vec![
            "href",
            "type",
            "length",
            "title",
            "duration",
            "json_extensions",
        ]
    }

    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.keys()
            .into_iter()
            .map(|key| self.__getitem__(py, key))
            .collect()
    }

    fn items(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.keys()
            .into_iter()
            .map(|key| Ok((key.to_string(), self.__getitem__(py, key)?)))
            .collect()
    }

    /// `copy.copy`: the copy shares `json_extensions`, whether it was read before or not.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.json_extensions(py)?;
        Ok(self.clone())
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, self.json_extensions.materialized(py))
    }
}

#[pyclass(name = "Content", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyContent {
    inner: CoreContent,
}

impl PyContent {
    pub const fn from_core(core: CoreContent) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyContent {
    #[getter]
    fn value(&self) -> &str {
        &self.inner.value
    }

    #[getter]
    #[pyo3(name = "type")]
    fn content_type(&self) -> Option<&str> {
        self.inner.content_type.as_deref()
    }

    #[getter]
    fn language(&self) -> Option<&str> {
        self.inner.language.as_deref()
    }

    #[getter]
    fn base(&self) -> Option<&str> {
        self.inner.base.as_deref()
    }

    /// Out-of-line content URL (Atom `<content src="...">`, RFC 4287 §4.1.3.2)
    #[getter]
    fn src(&self) -> Option<&str> {
        self.inner.src.as_deref()
    }

    fn __repr__(&self) -> String {
        format!(
            "Content(type='{}', value='{}')",
            self.inner.content_type.as_deref().unwrap_or("text/plain"),
            self.inner.value.chars().take(50).collect::<String>()
        )
    }

    fn __getitem__(&self, key: &str) -> PyResult<Option<String>> {
        match key {
            "value" => Ok(Some(self.inner.value.clone())),
            "type" => Ok(self.inner.content_type.as_deref().map(str::to_owned)),
            "language" => Ok(self.inner.language.as_deref().map(str::to_owned)),
            "base" => Ok(self.inner.base.as_deref().map(str::to_owned)),
            "src" => Ok(self.inner.src.as_deref().map(str::to_owned)),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(key, "value" | "type" | "language" | "base")
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, key: &str, default: Option<String>) -> Option<String> {
        match self.__getitem__(key) {
            Ok(v) => v.or(default),
            Err(_) => default,
        }
    }

    fn keys(&self) -> Vec<&'static str> {
        vec!["value", "type", "language", "base"]
    }

    fn values(&self) -> Vec<Option<String>> {
        vec![
            Some(self.inner.value.clone()),
            self.inner.content_type.as_deref().map(str::to_owned),
            self.inner.language.as_deref().map(str::to_owned),
            self.inner.base.as_deref().map(str::to_owned),
        ]
    }

    fn items(&self) -> Vec<(String, Option<String>)> {
        self.keys()
            .into_iter()
            .zip(self.values())
            .map(|(k, v)| (k.to_string(), v))
            .collect()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

#[pyclass(name = "Generator", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyGenerator {
    inner: CoreGenerator,
}

impl PyGenerator {
    pub const fn from_core(core: CoreGenerator) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PyGenerator {
    /// Generator name (text content of the `<generator>` element)
    #[getter]
    fn name(&self) -> &str {
        &self.inner.name
    }

    /// Generator URI (feedparser compatibility alias for `name`)
    #[getter]
    fn value(&self) -> &str {
        &self.inner.name
    }

    /// Generator URI (`href` attribute, matching Python feedparser API)
    #[getter]
    fn href(&self) -> Option<&str> {
        self.inner.href.as_deref()
    }

    #[getter]
    fn version(&self) -> Option<&str> {
        self.inner.version.as_deref()
    }

    fn __repr__(&self) -> String {
        format!(
            "Generator(name='{}', version='{}')",
            self.inner.name,
            self.inner.version.as_deref().unwrap_or("unknown")
        )
    }

    fn __getitem__(&self, key: &str) -> PyResult<Option<String>> {
        match key {
            "name" => Ok(Some(self.inner.name.clone())),
            "href" => Ok(self.inner.href.as_deref().map(str::to_owned)),
            "version" => Ok(self.inner.version.as_deref().map(str::to_owned)),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(key, "name" | "href" | "version")
    }

    #[pyo3(signature = (key, default = None))]
    fn get(&self, key: &str, default: Option<String>) -> Option<String> {
        match self.__getitem__(key) {
            Ok(v) => v.or(default),
            Err(_) => default,
        }
    }

    fn keys(&self) -> Vec<&'static str> {
        vec!["name", "href", "version"]
    }

    fn values(&self) -> Vec<Option<String>> {
        vec![
            Some(self.inner.name.clone()),
            self.inner.href.as_deref().map(str::to_owned),
            self.inner.version.as_deref().map(str::to_owned),
        ]
    }

    fn items(&self) -> Vec<(String, Option<String>)> {
        self.keys()
            .into_iter()
            .zip(self.values())
            .map(|(k, v)| (k.to_string(), v))
            .collect()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

#[pyclass(name = "Source", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PySource {
    inner: CoreSource,
    links: Cached<Vec<Py<PyLink>>>,
}

impl PySource {
    pub const fn from_core(core: CoreSource) -> Self {
        Self {
            inner: core,
            links: Cached::new(),
        }
    }
}

/// Rebuilds a source from the state written by its `__reduce__`.
#[pyfunction]
#[pyo3(name = "_restore_source")]
pub fn restore_source(
    py: Python<'_>,
    state: &[u8],
    links: Option<Vec<Py<PyLink>>>,
) -> PyResult<PySource> {
    Ok(PySource {
        inner: decode(state)?,
        links: Cached::restored(py, links),
    })
}

#[pymethods]
#[expect(
    clippy::unused_self,
    reason = "Python dict-protocol methods take `&self` even when the key list is constant"
)]
impl PySource {
    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    /// Primary source URL (Python feedparser API name).
    #[getter]
    fn href(&self) -> Option<&str> {
        self.inner.href.as_deref()
    }

    /// Primary source URL: Atom `<source><link href="..."/>` or RSS `<source url="...">` fallback.
    #[getter]
    fn link(&self) -> Option<&str> {
        self.inner.link.as_deref().or(self.inner.href.as_deref())
    }

    /// Source author flat string (Atom `<source><author>`)
    #[getter]
    fn author(&self) -> Option<&str> {
        self.inner.author.as_deref()
    }

    #[getter]
    fn id(&self) -> Option<&str> {
        self.inner.id.as_deref()
    }

    #[getter]
    fn links(&self, py: Python<'_>) -> PyResult<Vec<Py<PyLink>>> {
        self.links.list(py, &self.inner.links, PyLink::from_core)
    }

    /// Raw updated date string (timezone preserved).
    #[getter]
    fn updated(&self) -> Option<&str> {
        self.inner.updated_str.as_deref()
    }

    /// Parsed updated date as `time.struct_time`.
    #[getter]
    fn updated_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.updated)
    }

    #[getter]
    fn rights(&self) -> Option<&str> {
        self.inner.rights.as_deref()
    }

    #[getter]
    const fn guidislink(&self) -> Option<bool> {
        self.inner.guidislink
    }

    fn __repr__(&self) -> String {
        self.inner.title.as_ref().map_or_else(
            || "Source()".to_string(),
            |title| format!("Source(title='{title}')"),
        )
    }

    fn __contains__(&self, key: &str) -> bool {
        matches!(
            key,
            "title"
                | "href"
                | "link"
                | "id"
                | "links"
                | "updated"
                | "updated_parsed"
                | "rights"
                | "guidislink"
        )
    }

    /// Returns the value for `key` if present, otherwise returns `default` (None if omitted).
    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
    }

    fn keys(&self) -> Vec<&'static str> {
        vec![
            "title",
            "href",
            "link",
            "id",
            "links",
            "updated",
            "updated_parsed",
            "rights",
            "guidislink",
        ]
    }

    fn values(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.keys()
            .into_iter()
            .map(|key| self.__getitem__(py, key))
            .collect()
    }

    fn items(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        self.keys()
            .into_iter()
            .map(|key| Ok((key.to_string(), self.__getitem__(py, key)?)))
            .collect()
    }

    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        match key {
            "title" => Ok(self
                .inner
                .title
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "href" => Ok(self
                .inner
                .href
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "link" => Ok(self
                .inner
                .link
                .as_deref()
                .or(self.inner.href.as_deref())
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "author" => Ok(self
                .inner
                .author
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "id" => Ok(self
                .inner
                .id
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "links" => self.links(py)?.into_py_any(py),
            "updated" => Ok(self
                .inner
                .updated_str
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "updated_parsed" => Ok(optional_datetime_to_struct_time(py, self.inner.updated)?
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "rights" => Ok(self
                .inner
                .rights
                .as_deref()
                .into_pyobject(py)?
                .into_any()
                .unbind()),
            "guidislink" => Ok(self.inner.guidislink.into_pyobject(py)?.into_any().unbind()),
            _ => Err(pyo3::exceptions::PyKeyError::new_err(key.to_string())),
        }
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedLinked> {
        reduce_linked(
            py,
            "_restore_source",
            &self.inner,
            self.links.materialized(py),
        )
    }

    /// `copy.copy`: the copy shares the links, whether they were read before or not.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.links(py)?;
        Ok(self.clone())
    }
}

#[pyclass(name = "Cloud", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyCloud {
    inner: CoreCloud,
}

impl PyCloud {
    pub const fn from_core(core: CoreCloud) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
impl PyCloud {
    #[getter]
    fn domain(&self) -> Option<&str> {
        self.inner.domain.as_deref()
    }

    #[getter]
    fn port(&self) -> Option<&str> {
        self.inner.port.as_deref()
    }

    #[getter]
    fn path(&self) -> Option<&str> {
        self.inner.path.as_deref()
    }

    #[getter]
    #[pyo3(name = "registerprocedure")]
    fn register_procedure(&self) -> Option<&str> {
        self.inner.register_procedure.as_deref()
    }

    #[getter]
    fn protocol(&self) -> Option<&str> {
        self.inner.protocol.as_deref()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

#[pyclass(name = "TextInput", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyTextInput {
    inner: CoreTextInput,
}

impl PyTextInput {
    pub const fn from_core(core: CoreTextInput) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
impl PyTextInput {
    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    #[getter]
    fn description(&self) -> Option<&str> {
        self.inner.description.as_deref()
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name.as_deref()
    }

    #[getter]
    fn link(&self) -> Option<&str> {
        self.inner.link.as_deref()
    }

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}
