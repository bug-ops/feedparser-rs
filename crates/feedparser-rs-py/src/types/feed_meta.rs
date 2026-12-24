use feedparser_rs::FeedMeta as CoreFeedMeta;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyAttributeError, PyKeyError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator};

use crate::pickle::{decode, encode, restorer};

use super::cached::{Cached, PeopleAndLinks, PeopleAndLinksState, TextDetails};
use super::common::dict_get;
use super::common::{
    PyCloud, PyGenerator, PyImage, PyLink, PyPerson, PyTag, PyTextConstruct, PyTextInput,
    json_extensions_to_py_dict,
};
use super::compat::feed_alias;
use super::datetime::optional_datetime_to_struct_time;
use super::dict::DictLike;
use super::geo::geo_location_to_py_dict;
use super::keys::FeedKey;
use super::media::{PyMediaContent, PyMediaThumbnail, media_rating_to_py_dict};
use super::podcast::{PyItunesFeedMeta, PyPodcastMeta};
use super::syndication::PySyndicationMeta;

#[pyclass(name = "FeedMeta", module = "feedparser_rs", from_py_object)]
pub struct PyFeedMeta {
    inner: CoreFeedMeta,
    json_extensions: Py<PyDict>,
    details: TextDetails,
    people: PeopleAndLinks,
    generator_detail: Cached<Option<Py<PyGenerator>>>,
    image: Cached<Option<Py<PyImage>>>,
    r#where: Cached<Option<Py<PyDict>>>,
    media_rating: Cached<Option<Py<PyDict>>>,
}

/// Arguments of `_restore_feed`.
type ReduceArgs = (Vec<u8>, Py<PyDict>, PeopleAndLinksState, ChildrenState);

/// Pickle state of the other children that can carry edits.
type ChildrenState = (
    Option<Option<Py<PyImage>>>,
    Option<Option<Py<PyDict>>>,
    Option<Option<Py<PyDict>>>,
);

impl Clone for PyFeedMeta {
    fn clone(&self) -> Self {
        Python::attach(|py| Self {
            inner: self.inner.clone(),
            json_extensions: self.json_extensions.clone_ref(py),
            details: self.details.clone(),
            people: self.people.clone(),
            generator_detail: self.generator_detail.clone(),
            image: self.image.clone(),
            r#where: self.r#where.clone(),
            media_rating: self.media_rating.clone(),
        })
    }
}

impl PyFeedMeta {
    /// Builds a `PyFeedMeta`, eagerly converting `json_extensions` to a
    /// `Py<PyDict>` once (matching `PyParsedFeed::namespaces`) so the getter
    /// only needs to `clone_ref` rather than re-converting on every access.
    pub fn from_core(py: Python<'_>, mut core: CoreFeedMeta) -> PyResult<Self> {
        // The dict replaces the core map, so pickling stores the extensions once.
        let extensions = std::mem::take(&mut core.json_extensions);
        let json_extensions = json_extensions_to_py_dict(py, &extensions)?;
        Ok(Self {
            inner: core,
            json_extensions,
            details: TextDetails::default(),
            people: PeopleAndLinks::default(),
            generator_detail: Cached::new(),
            image: Cached::new(),
            r#where: Cached::new(),
            media_rating: Cached::new(),
        })
    }

    /// Builds every child that is handed out as the same object, so a shallow copy shares them.
    fn build_children(&self, py: Python<'_>) -> PyResult<()> {
        self.title_detail(py)?;
        self.subtitle_detail(py)?;
        self.summary_detail(py)?;
        self.rights_detail(py)?;
        self.links(py)?;
        self.authors(py)?;
        self.contributors(py)?;
        self.author_detail(py)?;
        self.publisher_detail(py)?;
        self.generator_detail(py)?;
        self.image(py)?;
        self.where_field(py)?;
        self.media_rating(py)?;
        Ok(())
    }

    /// Value behind a deprecated name: the first target that is not `None`.
    fn alias_value(&self, py: Python<'_>, name: &str) -> PyResult<Option<Py<PyAny>>> {
        for &target in feed_alias(name).unwrap_or_default() {
            let value = self.value(py, target)?;
            if !value.is_none(py) {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }

    /// Python object for `key`; an absent field is the Python `None`.
    fn value(&self, py: Python<'_>, key: FeedKey) -> PyResult<Py<PyAny>> {
        use FeedKey as K;
        let itunes = self.inner.itunes.as_deref();
        let syndication = self.inner.syndication.as_deref();
        match key {
            K::Title => self.title().into_py_any(py),
            K::TitleDetail => self.title_detail(py)?.into_py_any(py),
            K::Link => self.link().into_py_any(py),
            K::Links => self.links(py)?.into_py_any(py),
            K::Subtitle => self.subtitle().into_py_any(py),
            K::SubtitleDetail => self.subtitle_detail(py)?.into_py_any(py),
            K::Summary => self.summary().into_py_any(py),
            K::SummaryDetail => self.summary_detail(py)?.into_py_any(py),
            K::Updated => self.updated().into_py_any(py),
            K::UpdatedParsed => self.updated_parsed(py)?.into_py_any(py),
            K::Published => self.published().into_py_any(py),
            K::PublishedParsed => self.published_parsed(py)?.into_py_any(py),
            K::Author => self.author().into_py_any(py),
            K::AuthorDetail => self.author_detail(py)?.into_py_any(py),
            K::Authors => self.authors(py)?.into_py_any(py),
            K::Contributors => self.contributors(py)?.into_py_any(py),
            K::Publisher => self.publisher().into_py_any(py),
            K::PublisherDetail => self.publisher_detail(py)?.into_py_any(py),
            K::Language => self.language().into_py_any(py),
            K::Rights => self.rights().into_py_any(py),
            K::RightsDetail => self.rights_detail(py)?.into_py_any(py),
            K::Generator => self.generator().into_py_any(py),
            K::GeneratorDetail => self.generator_detail(py)?.into_py_any(py),
            K::Image => self.image(py)?.into_py_any(py),
            K::Icon => self.icon().into_py_any(py),
            K::Logo => self.logo().into_py_any(py),
            K::Tags => self.tags().into_py_any(py),
            K::Id => self.id().into_py_any(py),
            K::Ttl => self.ttl().into_py_any(py),
            K::Docs => self.docs().into_py_any(py),
            K::Itunes => self.itunes().into_py_any(py),
            K::Podcast => self.podcast().into_py_any(py),
            K::License => self.license().into_py_any(py),
            K::Syndication => self.syndication().into_py_any(py),
            K::DcCreator => self.dc_creator().into_py_any(py),
            K::DcPublisher => self.dc_publisher().into_py_any(py),
            K::DcRights => self.dc_rights().into_py_any(py),
            K::Where => self.where_field(py)?.into_py_any(py),
            K::NextUrl => self.next_url().into_py_any(py),
            K::MediaThumbnail => self.media_thumbnail().into_py_any(py),
            K::MediaContent => self.media_content().into_py_any(py),
            K::MediaRating => self.media_rating(py)?.into_py_any(py),
            K::MediaKeywords => self.media_keywords().into_py_any(py),
            K::Cloud => self.cloud().into_py_any(py),
            K::TextInput => self.textinput().into_py_any(py),
            K::SkipHours => self.skiphours(py)?.into_py_any(py),
            K::SkipDays => self.skipdays(py)?.into_py_any(py),
            K::JsonExtensions => self.json_extensions(py).into_py_any(py),
            K::ItunesAuthor => itunes.and_then(|i| i.author.as_deref()).into_py_any(py),
            K::ItunesExplicit => itunes.and_then(|i| i.explicit).into_py_any(py),
            K::ItunesImage => itunes.and_then(|i| i.image.as_deref()).into_py_any(py),
            K::ItunesBlock => itunes.and_then(|i| i.block).into_py_any(py),
            K::ItunesComplete => itunes.and_then(|i| i.complete.as_deref()).into_py_any(py),
            K::ItunesType => itunes
                .and_then(|i| i.podcast_type.as_deref())
                .into_py_any(py),
            K::ItunesNewFeedUrl => itunes
                .and_then(|i| i.new_feed_url.as_deref())
                .into_py_any(py),
            K::SyUpdatePeriod => syndication
                .and_then(|s| {
                    s.update_period
                        .as_ref()
                        .map(feedparser_rs::UpdatePeriod::as_str)
                })
                .into_py_any(py),
            K::SyUpdateFrequency => syndication
                .and_then(|s| s.update_frequency.as_deref())
                .into_py_any(py),
            K::SyUpdateBase => syndication
                .and_then(|s| s.update_base.as_deref())
                .into_py_any(py),
            K::GeoLat => self.geo_lat().into_py_any(py),
            K::GeoLong => self.geo_long().into_py_any(py),
        }
    }
}

#[pymethods]
impl PyFeedMeta {
    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }

    #[getter]
    fn title_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyTextConstruct>>> {
        self.details.title.optional(
            py,
            self.inner.title_detail.as_ref(),
            PyTextConstruct::from_core,
        )
    }

    #[getter]
    fn link(&self) -> Option<&str> {
        self.inner.link.as_deref()
    }

    #[getter]
    fn links(&self, py: Python<'_>) -> PyResult<Vec<Py<PyLink>>> {
        self.people
            .links
            .list(py, &self.inner.links, PyLink::from_core)
    }

    #[getter]
    fn subtitle(&self) -> Option<&str> {
        self.inner.subtitle.as_deref()
    }

    #[getter]
    fn subtitle_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyTextConstruct>>> {
        self.details.subtitle.optional(
            py,
            self.inner.subtitle_detail.as_ref(),
            PyTextConstruct::from_core,
        )
    }

    #[getter]
    fn summary(&self) -> Option<&str> {
        self.inner.summary.as_deref()
    }

    #[getter]
    fn summary_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyTextConstruct>>> {
        self.details.summary.optional(
            py,
            self.inner.summary_detail.as_ref(),
            PyTextConstruct::from_core,
        )
    }

    #[getter]
    fn updated(&self) -> Option<&str> {
        self.inner.updated_str.as_deref()
    }

    #[getter]
    fn updated_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.updated)
    }

    #[getter]
    fn published(&self) -> Option<&str> {
        self.inner.published_str.as_deref()
    }

    #[getter]
    fn published_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.published)
    }

    #[getter]
    fn author(&self) -> Option<&str> {
        self.inner.author.as_deref()
    }

    #[getter]
    fn author_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyPerson>>> {
        self.people.author_detail.optional(
            py,
            self.inner.author_detail.as_ref(),
            PyPerson::from_core,
        )
    }

    #[getter]
    fn authors(&self, py: Python<'_>) -> PyResult<Vec<Py<PyPerson>>> {
        self.people
            .authors
            .list(py, &self.inner.authors, PyPerson::from_core)
    }

    #[getter]
    fn contributors(&self, py: Python<'_>) -> PyResult<Vec<Py<PyPerson>>> {
        self.people
            .contributors
            .list(py, &self.inner.contributors, PyPerson::from_core)
    }

    #[getter]
    fn publisher(&self) -> Option<&str> {
        self.inner.publisher.as_deref()
    }

    #[getter]
    fn publisher_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyPerson>>> {
        self.people.publisher_detail.optional(
            py,
            self.inner.publisher_detail.as_ref(),
            PyPerson::from_core,
        )
    }

    #[getter]
    fn language(&self) -> Option<&str> {
        self.inner.language.as_deref()
    }

    #[getter]
    fn rights(&self) -> Option<&str> {
        self.inner.rights.as_deref()
    }

    #[getter]
    fn rights_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyTextConstruct>>> {
        self.details.rights.optional(
            py,
            self.inner.rights_detail.as_ref(),
            PyTextConstruct::from_core,
        )
    }

    #[getter]
    fn generator(&self) -> Option<&str> {
        self.inner.generator.as_deref()
    }

    #[getter]
    fn generator_detail(&self, py: Python<'_>) -> PyResult<Option<Py<PyGenerator>>> {
        self.generator_detail.optional(
            py,
            self.inner.generator_detail.as_ref(),
            PyGenerator::from_core,
        )
    }

    #[getter]
    fn image(&self, py: Python<'_>) -> PyResult<Option<Py<PyImage>>> {
        self.image
            .optional(py, self.inner.image.as_ref(), PyImage::from_core)
    }

    #[getter]
    fn icon(&self) -> Option<&str> {
        self.inner.icon.as_deref()
    }

    #[getter]
    fn logo(&self) -> Option<&str> {
        self.inner.logo.as_deref()
    }

    #[getter]
    fn tags(&self) -> Vec<PyTag> {
        self.inner
            .tags
            .iter()
            .map(|t| PyTag::from_core(t.clone()))
            .collect()
    }

    #[getter]
    fn id(&self) -> Option<&str> {
        self.inner.id.as_deref()
    }

    #[getter]
    fn ttl(&self) -> Option<&str> {
        self.inner.ttl.as_deref()
    }

    #[getter]
    fn docs(&self) -> Option<&str> {
        self.inner.docs.as_deref()
    }

    #[getter]
    fn itunes(&self) -> Option<PyItunesFeedMeta> {
        self.inner
            .itunes
            .as_deref()
            .map(|i| PyItunesFeedMeta::from_core(i.clone()))
    }

    #[getter]
    fn podcast(&self) -> Option<PyPodcastMeta> {
        self.inner
            .podcast
            .as_deref()
            .map(|p| PyPodcastMeta::from_core(p.clone()))
    }

    #[getter]
    fn license(&self) -> Option<&str> {
        self.inner.license.as_deref()
    }

    #[getter]
    fn syndication(&self) -> Option<PySyndicationMeta> {
        self.inner
            .syndication
            .as_deref()
            .map(|s| PySyndicationMeta::from_core(s.clone()))
    }

    #[getter]
    fn dc_creator(&self) -> Option<&str> {
        self.inner.dc_creator.as_deref()
    }

    #[getter]
    fn dc_publisher(&self) -> Option<&str> {
        self.inner.dc_publisher.as_deref()
    }

    #[getter]
    fn dc_rights(&self) -> Option<&str> {
        self.inner.dc_rights.as_deref()
    }

    #[getter]
    #[pyo3(name = "where")]
    fn where_field(&self, py: Python<'_>) -> PyResult<Option<Py<PyDict>>> {
        self.r#where
            .dict(py, self.inner.r#where.as_deref(), geo_location_to_py_dict)
    }

    #[getter]
    fn geo_lat(&self) -> Option<&str> {
        self.inner.geo_lat.as_deref()
    }

    #[getter]
    fn geo_long(&self) -> Option<&str> {
        self.inner.geo_long.as_deref()
    }

    #[getter]
    fn next_url(&self) -> Option<&str> {
        self.inner.next_url.as_deref()
    }

    #[getter]
    fn media_thumbnail(&self) -> Vec<PyMediaThumbnail> {
        self.inner
            .media_thumbnail
            .iter()
            .map(|t| PyMediaThumbnail::from_core(t.clone()))
            .collect()
    }

    #[getter]
    fn media_content(&self) -> Vec<PyMediaContent> {
        self.inner
            .media_content
            .iter()
            .map(|c| PyMediaContent::from_core(c.clone()))
            .collect()
    }

    #[getter]
    fn media_rating(&self, py: Python<'_>) -> PyResult<Option<Py<PyDict>>> {
        self.media_rating.dict(
            py,
            self.inner.media_rating.as_ref(),
            media_rating_to_py_dict,
        )
    }

    #[getter]
    fn media_keywords(&self) -> Option<&str> {
        self.inner.media_keywords.as_deref()
    }

    #[getter]
    fn cloud(&self) -> Option<PyCloud> {
        self.inner
            .cloud
            .as_ref()
            .map(|c| PyCloud::from_core(c.clone()))
    }

    #[getter]
    fn textinput(&self) -> Option<PyTextInput> {
        self.inner
            .textinput
            .as_ref()
            .map(|t| PyTextInput::from_core(t.clone()))
    }

    #[getter]
    fn skiphours(&self, py: Python<'_>) -> PyResult<Py<pyo3::types::PyList>> {
        let list = pyo3::types::PyList::new(py, &self.inner.skiphours)?;
        Ok(list.unbind())
    }

    #[getter]
    fn skipdays(&self, py: Python<'_>) -> PyResult<Py<pyo3::types::PyList>> {
        let list = pyo3::types::PyList::new(
            py,
            self.inner.skipdays.iter().map(std::string::String::as_str),
        )?;
        Ok(list.unbind())
    }

    #[getter]
    fn json_extensions(&self, py: Python<'_>) -> Py<PyDict> {
        self.json_extensions.clone_ref(py)
    }

    /// Returns the value for `key` if present, otherwise returns `default` (None if omitted).
    ///
    /// Provides `dict.get()` compatibility for Python feedparser consumers.
    /// Unlike `__getitem__`, this method never raises `KeyError`.
    #[pyo3(signature = (key, default = None))]
    fn get(&self, py: Python<'_>, key: &str, default: Option<Py<PyAny>>) -> Py<PyAny> {
        dict_get(py, self.__getitem__(py, key), default)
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
        Ok((
            restorer(py, "_restore_feed")?,
            (
                encode(&self.inner)?,
                self.json_extensions.clone_ref(py),
                self.people.state(py),
                (
                    self.image.materialized(py),
                    self.r#where.materialized(py),
                    self.media_rating.materialized(py),
                ),
            ),
        ))
    }

    /// `copy.copy`: the copy shares every child, whichever getters ran before.
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        self.build_children(py)?;
        Ok(self.clone())
    }

    fn __repr__(&self) -> String {
        format!(
            "FeedMeta(title='{}', link='{}')",
            self.inner.title.as_deref().unwrap_or("untitled"),
            self.inner.link.as_deref().unwrap_or("no-link")
        )
    }

    /// Provides backward compatibility for deprecated Python feedparser field names.
    ///
    /// Maps old field names to their modern equivalents:
    /// - `description` → `subtitle` (or `summary` as fallback)
    /// - `tagline` → `subtitle`
    /// - `modified` → `updated`
    /// - `copyright` → `rights`
    /// - `date` → `updated` (or `published` as fallback)
    /// - `url` → `link`
    ///
    /// This method is called by Python when normal attribute lookup fails.
    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        self.alias_value(py, name)?.ok_or_else(|| {
            PyAttributeError::new_err(format!("'FeedMeta' object has no attribute '{name}'"))
        })
    }

    /// Provides dict-style access to fields for Python feedparser compatibility.
    ///
    /// Supports both modern field names and deprecated aliases.
    /// This method is called by Python when using dict-style access: `feed['title']`.
    ///
    /// Raises `KeyError` for unknown keys (unlike __getattr__ which raises `AttributeError`).
    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        let value = match FeedKey::from_key(key) {
            Some(field) => Some(self.value(py, field)?),
            None => self.alias_value(py, key)?,
        };
        value.ok_or_else(|| PyKeyError::new_err(format!("'{key}'")))
    }
}

impl DictLike for PyFeedMeta {
    fn field_names(&self, py: Python<'_>) -> PyResult<Vec<&'static str>> {
        let mut names = Vec::new();
        for &key in FeedKey::LISTED {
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

/// Rebuilds an object from the state written by its `__reduce__`.
#[pyfunction]
#[pyo3(name = "_restore_feed")]
pub fn restore_feed(
    py: Python<'_>,
    state: &[u8],
    json_extensions: Py<PyDict>,
    people: PeopleAndLinksState,
    children: ChildrenState,
) -> PyResult<PyFeedMeta> {
    let (image, geo, media_rating) = children;
    Ok(PyFeedMeta {
        inner: decode(state)?,
        json_extensions,
        details: TextDetails::default(),
        people: PeopleAndLinks::restored(py, people),
        generator_detail: Cached::new(),
        image: Cached::restored(py, image),
        r#where: Cached::restored(py, geo),
        media_rating: Cached::restored(py, media_rating),
    })
}
