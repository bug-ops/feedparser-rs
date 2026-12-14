use crate::pickle::{ReducedNested, reduce_nested};
use feedparser_rs::namespace::georss::{GeoLocation as CoreGeoLocation, GeoType};
use pyo3::prelude::*;
use pyo3::types::PyDict;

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

    fn __reduce__(&self, py: Python<'_>) -> PyResult<ReducedNested> {
        reduce_nested::<Self>(py, &self.inner, None)
    }
}

/// Convert a [`CoreGeoLocation`] to a Python dict matching the Python feedparser `where` format:
/// `{'type': 'Point', 'coordinates': (lon, lat)}` (`GeoJSON` coordinate order).
pub(super) fn geo_location_to_py_dict(
    py: Python<'_>,
    geo: &CoreGeoLocation,
) -> PyResult<Py<PyAny>> {
    let dict = PyDict::new(py);
    let type_str = match geo.geo_type {
        GeoType::Point => "Point",
        GeoType::Line => "LineString",
        GeoType::Polygon => "Polygon",
        GeoType::Box => "Box",
        _ => "Unknown",
    };
    dict.set_item("type", type_str)?;
    if geo.geo_type == GeoType::Point {
        if let Some(&(lat, lon)) = geo.coordinates.first() {
            dict.set_item("coordinates", (lon, lat))?;
        } else {
            dict.set_item("coordinates", py.None())?;
        }
    } else {
        let coords: Vec<(f64, f64)> = geo
            .coordinates
            .iter()
            .map(|&(lat, lon)| (lon, lat))
            .collect();
        dict.set_item("coordinates", coords)?;
    }
    Ok(dict.into_any().unbind())
}
