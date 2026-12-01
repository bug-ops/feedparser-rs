use feedparser_rs::namespace::georss::{GeoLocation as CoreGeoLocation, GeoType};
use pyo3::prelude::*;

/// Represents a `GeoRSS` geographic location.
///
/// `GeoRSS` is a namespace extension that adds geographic information to RSS feeds.
/// Supports points, lines, polygons, and bounding boxes with coordinate data.
#[pyclass(name = "GeoLocation", module = "feedparser_rs", from_py_object)]
#[derive(Clone)]
pub struct PyGeoLocation {
    inner: CoreGeoLocation,
}

impl PyGeoLocation {
    pub const fn from_core(core: CoreGeoLocation) -> Self {
        Self { inner: core }
    }
}

#[pymethods]
impl PyGeoLocation {
    #[getter]
    const fn geo_type(&self) -> &str {
        match self.inner.geo_type {
            GeoType::Point => "point",
            GeoType::Line => "line",
            GeoType::Polygon => "polygon",
            GeoType::Box => "box",
            _ => "unknown",
        }
    }

    #[getter]
    fn coordinates(&self) -> Vec<(f64, f64)> {
        self.inner.coordinates.clone()
    }

    #[getter]
    fn srs_name(&self) -> Option<&str> {
        self.inner.srs_name.as_deref()
    }

    #[getter]
    const fn elev(&self) -> Option<f64> {
        self.inner.elev
    }

    #[getter]
    fn feature_type_tag(&self) -> Option<&str> {
        self.inner.feature_type_tag.as_deref()
    }

    #[getter]
    fn feature_name(&self) -> Option<&str> {
        self.inner.feature_name.as_deref()
    }

    #[getter]
    fn relationship_tag(&self) -> Option<&str> {
        self.inner.relationship_tag.as_deref()
    }

    fn __repr__(&self) -> String {
        match self.inner.geo_type {
            GeoType::Point => self.inner.coordinates.first().map_or_else(
                || "GeoLocation(geo_type='point', coordinates=[])".to_string(),
                |coord| {
                    format!(
                        "GeoLocation(geo_type='point', coordinates=[({}, {})])",
                        coord.0, coord.1
                    )
                },
            ),
            _ => format!(
                "GeoLocation(geo_type='{}', coordinates={})",
                self.geo_type(),
                self.inner.coordinates.len()
            ),
        }
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}
