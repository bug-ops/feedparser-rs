use feedparser_rs::Entry as CoreEntry;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyAttributeError, PyKeyError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator};

use crate::pickle::{decode, encode, restorer};

use super::cached::{Cached, PeopleAndLinks, PeopleAndLinksState, TextDetails};
use super::common::dict_get;
use super::common::{
    PyContent, PyEnclosure, PyImage, PyLink, PyPerson, PySource, PyTag, PyTextConstruct,
    json_extensions_to_py_dict,
};
use super::compat::entry_alias;
use super::datetime::{optional_datetime_to_struct_time, timestamp_to_rfc3339};
use super::dict::DictLike;
use super::geo::geo_location_to_py_dict;
use super::keys::EntryKey;
use super::media::{
    PyMediaContent, PyMediaCopyright, PyMediaCredit, PyMediaRating, PyMediaThumbnail,
};
use super::podcast::{PyItunesEntryMeta, PyPodcastEntryMeta, PyPodcastPerson, PyPodcastTranscript};
use super::thread::{PyInReplyTo, in_reply_to_py_dict};

#[pyclass(name = "Entry", module = "feedparser_rs", from_py_object)]
pub struct PyEntry {
    inner: CoreEntry,
    json_extensions: Py<PyDict>,
    details: TextDetails,
    people: PeopleAndLinks,
    enclosures: Cached<Vec<Py<PyEnclosure>>>,
    source: Cached<Option<Py<PySource>>>,
    image: Cached<Option<Py<PyImage>>>,
    r#where: Cached<Option<Py<PyDict>>>,
    first_reply: Cached<Option<Py<PyDict>>>,
    media_rating: Cached<Option<Py<PyMediaRating>>>,
}

/// Arguments of `_restore_entry`.
type ReduceArgs = (Vec<u8>, Py<PyDict>, PeopleAndLinksState, ChildrenState);

/// Pickle state of the other children that can carry edits.
type ChildrenState = (
    Option<Vec<Py<PyEnclosure>>>,
    Option<Option<Py<PySource>>>,
    Option<Option<Py<PyImage>>>,
    Option<Option<Py<PyDict>>>,
    Option<Option<Py<PyDict>>>,
);

impl Clone for PyEntry {
    fn clone(&self) -> Self {
        Python::attach(|py| Self {
            inner: self.inner.clone(),
            json_extensions: self.json_extensions.clone_ref(py),
            details: self.details.clone(),
            people: self.people.clone(),
            enclosures: self.enclosures.clone(),
            source: self.source.clone(),
            image: self.image.clone(),
            r#where: self.r#where.clone(),
            first_reply: self.first_reply.clone(),
            media_rating: self.media_rating.clone(),
        })
    }
}

impl PyEntry {
    /// Builds a `PyEntry`, eagerly converting `json_extensions` to a
    /// `Py<PyDict>` once (matching `PyParsedFeed::namespaces`) so the getter
    /// only needs to `clone_ref` rather than re-converting on every access.
    pub fn from_core(py: Python<'_>, mut core: CoreEntry) -> PyResult<Self> {
        // The dict replaces the core map, so pickling stores the extensions once.
        let extensions = std::mem::take(&mut core.json_extensions);
        let json_extensions = json_extensions_to_py_dict(py, &extensions)?;
        Ok(Self {
            inner: core,
            json_extensions,
            details: TextDetails::default(),
            people: PeopleAndLinks::default(),
            enclosures: Cached::new(),
            source: Cached::new(),
            image: Cached::new(),
            r#where: Cached::new(),
            first_reply: Cached::new(),
            media_rating: Cached::new(),
        })
    }

    /// Value behind a deprecated name: the first target that is not `None`.
    fn alias_value(&self, py: Python<'_>, name: &str) -> PyResult<Option<Py<PyAny>>> {
        for &target in entry_alias(name).unwrap_or_default() {
            let value = self.value(py, target)?;
            if !value.is_none(py) {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }

    /// Python object for `key`; an absent field is the Python `None`.
    fn value(&self, py: Python<'_>, key: EntryKey) -> PyResult<Py<PyAny>> {
        use EntryKey as K;
        let itunes = self.inner.itunes.as_deref();
        match key {
            K::Id => self.id().into_py_any(py),
            K::Title => self.title().into_py_any(py),
            K::TitleDetail => self.title_detail(py)?.into_py_any(py),
            K::Subtitle => self.subtitle().into_py_any(py),
            K::SubtitleDetail => self.subtitle_detail(py)?.into_py_any(py),
            K::Link => self.link().into_py_any(py),
            K::Links => self.links(py)?.into_py_any(py),
            K::Summary => self.summary().into_py_any(py),
            K::SummaryDetail => self.summary_detail(py)?.into_py_any(py),
            K::Content => self.content().into_py_any(py),
            K::Published => self.published().into_py_any(py),
            K::PublishedParsed => self.published_parsed(py)?.into_py_any(py),
            K::Updated => self.updated().into_py_any(py),
            K::UpdatedParsed => self.updated_parsed(py)?.into_py_any(py),
            K::Created => self.created().into_py_any(py),
            K::CreatedParsed => self.created_parsed(py)?.into_py_any(py),
            K::Expired => self.expired().into_py_any(py),
            K::ExpiredParsed => self.expired_parsed(py)?.into_py_any(py),
            K::Author => self.author().into_py_any(py),
            K::AuthorDetail => self.author_detail(py)?.into_py_any(py),
            K::Authors => self.authors(py)?.into_py_any(py),
            K::Contributors => self.contributors(py)?.into_py_any(py),
            K::Publisher => self.publisher().into_py_any(py),
            K::PublisherDetail => self.publisher_detail(py)?.into_py_any(py),
            K::Tags => self.tags().into_py_any(py),
            K::Enclosures => self.enclosures(py)?.into_py_any(py),
            K::Comments => self.comments().into_py_any(py),
            K::Source => self.source(py)?.into_py_any(py),
            K::Itunes => self.itunes().into_py_any(py),
            K::Image => self.image(py)?.into_py_any(py),
            K::PodcastTranscripts => self.podcast_transcripts().into_py_any(py),
            K::PodcastPersons => self.podcast_persons().into_py_any(py),
            K::License => self.license().into_py_any(py),
            K::Where => self.where_field(py)?.into_py_any(py),
            K::DcCreator => self.dc_creator().into_py_any(py),
            K::DcDate => self.dc_date().into_py_any(py),
            K::DcDateParsed => self.dc_date_parsed(py)?.into_py_any(py),
            K::SlashComments => self.slash_comments().into_py_any(py),
            K::SlashHitParade => self.slash_hit_parade().into_py_any(py),
            K::WfwCommentRss => self.wfw_commentrss().into_py_any(py),
            K::Rights | K::Copyright => self.rights().into_py_any(py),
            K::RightsDetail | K::CopyrightDetail => self.rights_detail(py)?.into_py_any(py),
            K::DcRights => self.dc_rights().into_py_any(py),
            K::DcSubject => self.dc_subject().into_py_any(py),
            K::MediaThumbnail => self.media_thumbnail().into_py_any(py),
            K::MediaContent => self.media_content().into_py_any(py),
            K::MediaCredit => self.media_credit().into_py_any(py),
            K::MediaCopyright => self.media_copyright().into_py_any(py),
            K::MediaRating => self.media_rating(py)?.into_py_any(py),
            K::MediaKeywords => self.media_keywords().into_py_any(py),
            K::MediaDescription => self.media_description().into_py_any(py),
            K::MediaTitle => self.media_title().into_py_any(py),
            K::Podcast => self.podcast().into_py_any(py),
            K::ThrInReplyTo => self.thr_in_reply_to().into_py_any(py),
            K::ThrTotal => self.thr_total().into_py_any(py),
            K::GuidIsLink => self.guidislink().into_py_any(py),
            K::JsonExtensions => self.json_extensions(py).into_py_any(py),
            K::ItunesAuthor => itunes.and_then(|i| i.author.as_deref()).into_py_any(py),
            K::ItunesDuration => itunes.and_then(|i| i.duration.as_deref()).into_py_any(py),
            K::ItunesEpisode => itunes.and_then(|i| i.episode.as_deref()).into_py_any(py),
            K::ItunesSeason => itunes.and_then(|i| i.season.as_deref()).into_py_any(py),
            K::ItunesExplicit => itunes.and_then(|i| i.explicit).into_py_any(py),
            K::ItunesEpisodeType => itunes
                .and_then(|i| i.episode_type.as_deref())
                .into_py_any(py),
            K::ItunesImage => itunes.and_then(|i| i.image.as_deref()).into_py_any(py),
            K::ItunesTitle => itunes.and_then(|i| i.title.as_deref()).into_py_any(py),
            K::GeoLat => self.geo_lat().into_py_any(py),
            K::GeoLong => self.geo_long().into_py_any(py),
            K::ThrInReplyToFirst => self.first_in_reply_to(py)?.into_py_any(py),
            K::Language => self.language().into_py_any(py),
            K::ExternalUrl => self.external_url().into_py_any(py),
        }
    }

    /// `thr_in-reply-to` (hyphenated) is the Python feedparser form: the first reply as a dict.
    fn first_in_reply_to(&self, py: Python<'_>) -> PyResult<Option<Py<PyDict>>> {
        self.first_reply
            .dict(py, self.inner.in_reply_to.first(), in_reply_to_py_dict)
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
        self.enclosures(py)?;
        self.source(py)?;
        self.image(py)?;
        self.where_field(py)?;
        self.first_in_reply_to(py)?;
        self.media_rating(py)?;
        Ok(())
    }
}

#[pymethods]
impl PyEntry {
    #[getter]
    fn id(&self) -> Option<&str> {
        self.inner.id.as_deref()
    }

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
    fn content(&self) -> Vec<PyContent> {
        self.inner
            .content
            .iter()
            .map(|c| PyContent::from_core(c.clone()))
            .collect()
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
    fn updated(&self) -> Option<&str> {
        self.inner.updated_str.as_deref()
    }

    #[getter]
    fn updated_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.updated)
    }

    #[getter]
    fn created(&self) -> Option<&str> {
        self.inner.created_str.as_deref()
    }

    #[getter]
    fn created_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.created)
    }

    #[getter]
    fn expired(&self) -> Option<String> {
        self.inner.expired.map(timestamp_to_rfc3339)
    }

    #[getter]
    fn expired_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.expired)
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
    fn tags(&self) -> Vec<PyTag> {
        self.inner
            .tags
            .iter()
            .map(|t| PyTag::from_core(t.clone()))
            .collect()
    }

    #[getter]
    fn enclosures(&self, py: Python<'_>) -> PyResult<Vec<Py<PyEnclosure>>> {
        self.enclosures
            .list(py, &self.inner.enclosures, PyEnclosure::from_core)
    }

    #[getter]
    fn comments(&self) -> Option<&str> {
        self.inner.comments.as_deref()
    }

    #[getter]
    fn source(&self, py: Python<'_>) -> PyResult<Option<Py<PySource>>> {
        self.source
            .optional(py, self.inner.source.as_ref(), PySource::from_core)
    }

    #[getter]
    fn image(&self, py: Python<'_>) -> PyResult<Option<Py<PyImage>>> {
        self.image
            .optional(py, self.inner.image.as_ref(), PyImage::from_core)
    }

    #[getter]
    fn itunes(&self) -> Option<PyItunesEntryMeta> {
        self.inner
            .itunes
            .as_deref()
            .map(|i| PyItunesEntryMeta::from_core(i.clone()))
    }

    /// Returns podcast transcripts for this entry.
    ///
    /// Dual access pattern for feedparser compatibility:
    /// - `entry.podcast_transcripts` - Direct access (this method)
    /// - `entry.podcast.transcript` - Nested access via `PodcastEntryMeta`
    ///
    /// Both provide the same data. Use whichever pattern matches your code style.
    #[getter]
    fn podcast_transcripts(&self) -> Vec<PyPodcastTranscript> {
        self.inner
            .podcast_transcripts
            .iter()
            .map(|t| PyPodcastTranscript::from_core(t.clone()))
            .collect()
    }

    /// Returns podcast persons for this entry.
    ///
    /// Dual access pattern for feedparser compatibility:
    /// - `entry.podcast_persons` - Direct access (this method)
    /// - `entry.podcast.person` - Nested access via `PodcastEntryMeta`
    ///
    /// Both provide the same data. Use whichever pattern matches your code style.
    #[getter]
    fn podcast_persons(&self) -> Vec<PyPodcastPerson> {
        self.inner
            .podcast_persons
            .iter()
            .map(|p| PyPodcastPerson::from_core(p.clone()))
            .collect()
    }

    #[getter]
    fn license(&self) -> Option<&str> {
        self.inner.license.as_deref()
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
    fn dc_creator(&self) -> Option<&str> {
        self.inner.dc_creator.as_deref()
    }

    #[getter]
    fn slash_comments(&self) -> Option<String> {
        self.inner.slash_comments.map(|n| n.to_string())
    }

    #[getter]
    fn slash_hit_parade(&self) -> Option<&str> {
        self.inner.slash_hit_parade.as_deref()
    }

    #[getter]
    fn wfw_commentrss(&self) -> Option<&str> {
        self.inner.wfw_comment_rss.as_deref()
    }

    #[getter]
    const fn guidislink(&self) -> Option<bool> {
        self.inner.guidislink
    }

    #[getter]
    fn language(&self) -> Option<&str> {
        self.inner.language.as_deref()
    }

    #[getter]
    fn external_url(&self) -> Option<&str> {
        self.inner.external_url.as_deref()
    }

    #[getter]
    fn json_extensions(&self, py: Python<'_>) -> Py<PyDict> {
        self.json_extensions.clone_ref(py)
    }

    #[getter]
    fn dc_date(&self) -> Option<String> {
        self.inner.dc_date.map(timestamp_to_rfc3339)
    }

    #[getter]
    fn dc_date_parsed(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        optional_datetime_to_struct_time(py, self.inner.dc_date)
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
    fn dc_rights(&self) -> Option<&str> {
        self.inner.dc_rights.as_deref()
    }

    #[getter]
    fn dc_subject(&self) -> Vec<String> {
        self.inner.dc_subject.clone()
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
    fn media_credit(&self) -> Vec<PyMediaCredit> {
        self.inner
            .media_credit
            .iter()
            .map(|c| PyMediaCredit::from_core(c.clone()))
            .collect()
    }

    #[getter]
    fn media_copyright(&self) -> Option<PyMediaCopyright> {
        self.inner
            .media_copyright
            .as_ref()
            .map(|c| PyMediaCopyright::from_core(c.clone()))
    }

    #[getter]
    fn media_rating(&self, py: Python<'_>) -> PyResult<Option<Py<PyMediaRating>>> {
        self.media_rating.optional(
            py,
            self.inner.media_rating.as_ref(),
            PyMediaRating::from_core,
        )
    }

    #[getter]
    fn media_keywords(&self) -> Option<&str> {
        self.inner.media_keywords.as_deref()
    }

    #[getter]
    fn media_description(&self) -> Option<&str> {
        self.inner.media_description.as_deref()
    }

    #[getter]
    fn media_title(&self) -> Option<&str> {
        self.inner.media_title.as_deref()
    }

    #[getter]
    fn podcast(&self) -> Option<PyPodcastEntryMeta> {
        self.inner
            .podcast
            .as_deref()
            .map(|p| PyPodcastEntryMeta::from_core(p.clone()))
    }

    /// Atom Threading Extensions: entries this entry is a reply to.
    ///
    /// Returns a list of `InReplyTo` objects, one per `thr:in-reply-to` element.
    /// Python feedparser exposes this as `entry.thr_in_reply_to`.
    #[getter]
    fn thr_in_reply_to(&self) -> Vec<PyInReplyTo> {
        self.inner
            .in_reply_to
            .iter()
            .map(|r| PyInReplyTo::from_core(r.clone()))
            .collect()
    }

    /// Atom Threading Extensions: total response count.
    ///
    /// Returns the `thr:total` value as a string for Python feedparser compatibility.
    /// Python feedparser returns this as a string (e.g., `"5"`), not an integer.
    #[getter]
    fn thr_total(&self) -> Option<String> {
        self.inner.thr_total.map(|n| n.to_string())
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
            restorer(py, "_restore_entry")?,
            (
                encode(&self.inner)?,
                self.json_extensions.clone_ref(py),
                self.people.state(py),
                (
                    self.enclosures.materialized(py),
                    self.source.materialized(py),
                    self.image.materialized(py),
                    self.r#where.materialized(py),
                    self.first_reply.materialized(py),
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
            "Entry(title='{}', id='{}')",
            self.inner.title.as_deref().unwrap_or("untitled"),
            self.inner.id.as_deref().unwrap_or("no-id")
        )
    }

    /// Provides backward compatibility for deprecated Python feedparser field names.
    ///
    /// Maps old field names to their modern equivalents:
    /// - `guid` → `id`
    /// - `description` → `summary`
    /// - `issued` → `published`
    /// - `modified` → `updated`
    /// - `date` → `updated` (or `published` as fallback)
    ///
    /// This method is called by Python when normal attribute lookup fails.
    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        self.alias_value(py, name)?.ok_or_else(|| {
            PyAttributeError::new_err(format!("'Entry' object has no attribute '{name}'"))
        })
    }

    /// Provides dict-style access to fields for Python feedparser compatibility.
    ///
    /// Supports both modern field names and deprecated aliases.
    /// This method is called by Python when using dict-style access: `entry['title']`.
    ///
    /// Raises `KeyError` for unknown keys (unlike __getattr__ which raises `AttributeError`).
    fn __getitem__(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        let value = match EntryKey::from_key(key) {
            Some(field) => Some(self.value(py, field)?),
            None => self.alias_value(py, key)?,
        };
        value.ok_or_else(|| PyKeyError::new_err(format!("'{key}'")))
    }
}

impl DictLike for PyEntry {
    fn field_names(&self, py: Python<'_>) -> PyResult<Vec<&'static str>> {
        let mut names = Vec::new();
        for &key in EntryKey::LISTED {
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
#[pyo3(name = "_restore_entry")]
pub fn restore_entry(
    py: Python<'_>,
    state: &[u8],
    json_extensions: Py<PyDict>,
    people: PeopleAndLinksState,
    children: ChildrenState,
) -> PyResult<PyEntry> {
    let (enclosures, source, image, geo, first_reply) = children;
    Ok(PyEntry {
        inner: decode(state)?,
        json_extensions,
        details: TextDetails::default(),
        people: PeopleAndLinks::restored(py, people),
        enclosures: Cached::restored(py, enclosures),
        source: Cached::restored(py, source),
        image: Cached::restored(py, image),
        r#where: Cached::restored(py, geo),
        first_reply: Cached::restored(py, first_reply),
        media_rating: Cached::new(),
    })
}

// Rust-side because no core parser populates `expired`, so pytest cannot reach the `Some` path.
#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    #[test]
    fn test_expired_some_is_exposed_by_attribute_and_dict_access() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let mut core = CoreEntry::default();
            core.expired = Some(Timestamp::constant(1_736_944_200, 123_000_000));
            let entry = PyEntry::from_core(py, core)?;
            let expected = "2025-01-15T12:30:00.123+00:00";

            assert_eq!(entry.expired().as_deref(), Some(expected));
            assert_eq!(
                entry.__getitem__(py, "expired")?.extract::<String>(py)?,
                expected
            );

            let parsed = [
                entry.expired_parsed(py)?,
                Some(entry.__getitem__(py, "expired_parsed")?),
            ];
            for value in parsed {
                let fields = value
                    .map(|v| v.extract::<(i32, i32, i32, i32, i32, i32, i32, i32, i32)>(py))
                    .transpose()?;
                assert_eq!(fields, Some((2025, 1, 15, 12, 30, 0, 2, 15, 0)));
            }

            let keys = entry.keys(py)?;
            assert!(keys.contains(&"expired"));
            assert!(keys.contains(&"expired_parsed"));
            Ok(())
        })
    }
}
