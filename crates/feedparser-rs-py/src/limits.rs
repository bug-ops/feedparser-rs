use feedparser_rs::ParserLimits as CoreParserLimits;
use pyo3::prelude::*;

macro_rules! define_py_limits {
    ($($(#[doc = $doc:literal])* $field:ident, $setter:ident = $default:expr;)+) => {
        /// Resource limits for feed parsing (`DoS` protection)
        ///
        /// Every limit is a keyword-only argument; an omitted one keeps the core default.
        #[pyclass(name = "ParserLimits", module = "feedparser_rs", from_py_object)]
        #[derive(Clone)]
        pub struct PyParserLimits {
            inner: CoreParserLimits,
        }

        #[pymethods]
        impl PyParserLimits {
            #[new]
            #[pyo3(signature = (*, $($field = None),+))]
            #[expect(
                clippy::too_many_arguments,
                reason = "each parameter is a keyword argument of `ParserLimits()`"
            )]
            fn new($($field: Option<usize>),+) -> Self {
                let mut inner = CoreParserLimits::default();
                $(
                    if let Some(value) = $field {
                        inner.$field = value;
                    }
                )+
                Self { inner }
            }

            /// Limits for resource-constrained environments and untrusted feeds
            #[staticmethod]
            const fn strict() -> Self {
                Self { inner: CoreParserLimits::strict() }
            }

            /// Limits for trusted feeds with large data volumes
            #[staticmethod]
            const fn permissive() -> Self {
                Self { inner: CoreParserLimits::permissive() }
            }

            $(
                $(#[doc = $doc])*
                #[getter]
                const fn $field(&self) -> usize {
                    self.inner.$field
                }
            )+

            fn __repr__(&self) -> String {
                let parts = [
                    $(format!(concat!(stringify!($field), "={}"), self.inner.$field)),+
                ];
                format!("ParserLimits({})", parts.join(", "))
            }
        }
    };
}

feedparser_rs::__parser_limit_fields!(define_py_limits);

impl PyParserLimits {
    /// Convert to core `ParserLimits`
    pub(crate) const fn to_core_limits(&self) -> CoreParserLimits {
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_arguments_equal_the_core_defaults() {
        let limits = PyParserLimits {
            inner: CoreParserLimits::default(),
        };
        assert_eq!(limits.to_core_limits(), CoreParserLimits::default());
        assert_eq!(limits.max_feed_size_bytes(), 104_857_600);
    }

    #[test]
    fn presets_equal_the_core_presets() {
        assert_eq!(
            PyParserLimits::strict().to_core_limits(),
            CoreParserLimits::strict()
        );
        assert_eq!(
            PyParserLimits::permissive().to_core_limits(),
            CoreParserLimits::permissive()
        );
    }

    #[test]
    fn repr_lists_every_field() {
        let repr = PyParserLimits::strict().__repr__();
        assert!(repr.starts_with("ParserLimits(max_entries=1000"));
        assert!(repr.contains("max_json_extension_memory_bytes="));
    }
}
