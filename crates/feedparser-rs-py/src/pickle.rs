//! Pickle and copy support: each class reduces to a module-level restore function.
//!
//! The state is only meaningful to the version of this package that wrote it.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};

use crate::types::{common, geo, media, podcast, syndication, thread};

/// Restorer, then its arguments: class kind, encoded core value and, if it was built,
/// the `json_extensions` dict.
pub type ReducedNested = (Py<PyAny>, (String, Vec<u8>, Option<Py<PyDict>>));

/// Restorer, then its arguments: encoded core value and, if they were built, the links.
pub type ReducedLinked = (Py<PyAny>, (Vec<u8>, Option<Vec<Py<common::PyLink>>>));

/// A result class that other result objects hand out.
pub trait Nested {
    /// Name that leads back to this class on unpickling.
    const KIND: NestedClass;
}

/// Lists each nested class once; `extensions` marks those that carry `json_extensions`.
macro_rules! nested_classes {
    ($($variant:ident => $class:ty $(, $extensions:ident)?;)*) => {
        /// Closed set of classes `_restore_nested` can build.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum NestedClass {
            $($variant,)*
        }

        impl NestedClass {
            const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)*
                }
            }

            fn parse(kind: &str) -> Option<Self> {
                match kind {
                    $(k if k == stringify!($variant) => Some(Self::$variant),)*
                    _ => None,
                }
            }

            fn restore(
                self,
                py: Python<'_>,
                state: &[u8],
                json_extensions: Option<Py<PyDict>>,
            ) -> PyResult<Py<PyAny>> {
                match self {
                    $(Self::$variant => {
                        let object = nested_classes!(
                            @build $class, py, state, json_extensions $(, $extensions)?
                        );
                        Ok(Py::new(py, object)?.into_any())
                    })*
                }
            }
        }

        $(impl Nested for $class {
            const KIND: NestedClass = NestedClass::$variant;
        })*
    };
    (@build $class:ty, $py:ident, $state:ident, $dict:ident) => {{
        if $dict.is_some() {
            return Err(PyValueError::new_err("cannot unpickle: unexpected json_extensions"));
        }
        <$class>::from_core(decode($state)?)
    }};
    (@build $class:ty, $py:ident, $state:ident, $dict:ident, extensions) => {
        <$class>::restore($py, decode($state)?, $dict)
    };
}

nested_classes! {
    TextConstruct => common::PyTextConstruct;
    Link => common::PyLink, extensions;
    Person => common::PyPerson, extensions;
    Tag => common::PyTag;
    Enclosure => common::PyEnclosure, extensions;
    Content => common::PyContent;
    Generator => common::PyGenerator;
    Cloud => common::PyCloud;
    TextInput => common::PyTextInput;
    GeoLocation => geo::PyGeoLocation;
    SyndicationMeta => syndication::PySyndicationMeta;
    InReplyTo => thread::PyInReplyTo;
    MediaThumbnail => media::PyMediaThumbnail;
    MediaContent => media::PyMediaContent;
    MediaCredit => media::PyMediaCredit;
    MediaCopyright => media::PyMediaCopyright;
    MediaRating => media::PyMediaRating;
    ItunesFeedMeta => podcast::PyItunesFeedMeta;
    ItunesEntryMeta => podcast::PyItunesEntryMeta;
    ItunesOwner => podcast::PyItunesOwner;
    ItunesCategory => podcast::PyItunesCategory;
    PodcastMeta => podcast::PyPodcastMeta;
    PodcastTranscript => podcast::PyPodcastTranscript;
    PodcastFunding => podcast::PyPodcastFunding;
    PodcastPerson => podcast::PyPodcastPerson;
    PodcastChapters => podcast::PyPodcastChapters;
    PodcastSoundbite => podcast::PyPodcastSoundbite;
    PodcastEntryMeta => podcast::PyPodcastEntryMeta;
    PodcastValue => podcast::PyPodcastValue;
    PodcastValueRecipient => podcast::PyPodcastValueRecipient;
    PodcastValueTimeSplit => podcast::PyPodcastValueTimeSplit;
    PodcastRemoteItem => podcast::PyPodcastRemoteItem;
    PodcastChat => podcast::PyPodcastChat;
    PodcastLocation => podcast::PyPodcastLocation;
    PodcastTxt => podcast::PyPodcastTxt;
    PodcastUpdateFrequency => podcast::PyPodcastUpdateFrequency;
    PodcastFollow => podcast::PyPodcastFollow;
    PodcastSocialInteract => podcast::PyPodcastSocialInteract;
    PodcastAlternateEnclosure => podcast::PyPodcastAlternateEnclosure;
    PodcastAlternateEnclosureSource => podcast::PyPodcastAlternateEnclosureSource;
    PodcastIntegrity => podcast::PyPodcastIntegrity;
}

/// The `__reduce__` result of a nested object.
pub fn reduce_nested<T: Nested>(
    py: Python<'_>,
    core: &impl serde::Serialize,
    json_extensions: Option<Py<PyDict>>,
) -> PyResult<ReducedNested> {
    Ok((
        restorer(py, "_restore_nested")?,
        (T::KIND.as_str().to_owned(), encode(core)?, json_extensions),
    ))
}

/// The `__reduce__` result of an object that hands out its own links.
pub fn reduce_linked(
    py: Python<'_>,
    restore: &str,
    core: &impl serde::Serialize,
    links: Option<Vec<Py<common::PyLink>>>,
) -> PyResult<ReducedLinked> {
    Ok((restorer(py, restore)?, (encode(core)?, links)))
}

/// Rebuilds a nested object from the state written by its `__reduce__`.
#[pyfunction]
#[pyo3(name = "_restore_nested")]
fn restore_nested(
    py: Python<'_>,
    kind: &str,
    state: &[u8],
    json_extensions: Option<Py<PyDict>>,
) -> PyResult<Py<PyAny>> {
    NestedClass::parse(kind)
        .ok_or_else(|| PyValueError::new_err(format!("cannot unpickle: unknown class '{kind}'")))?
        .restore(py, state, json_extensions)
}

/// Registers the restore functions, which `pickle` looks up by name.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(
        crate::types::parsed_feed::restore_result,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(crate::types::feed_meta::restore_feed, m)?)?;
    m.add_function(wrap_pyfunction!(crate::types::entry::restore_entry, m)?)?;
    m.add_function(wrap_pyfunction!(common::restore_source, m)?)?;
    m.add_function(wrap_pyfunction!(common::restore_image, m)?)?;
    m.add_function(wrap_pyfunction!(restore_nested, m)?)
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
    serde_json::to_vec(value).map_err(|e| PyValueError::new_err(format!("cannot pickle: {e}")))
}

/// Reads back what `encode` wrote.
pub fn decode<T: serde::de::DeserializeOwned>(state: &[u8]) -> PyResult<T> {
    serde_json::from_slice(state)
        .map_err(|e| PyValueError::new_err(format!("cannot unpickle: {e}")))
}
