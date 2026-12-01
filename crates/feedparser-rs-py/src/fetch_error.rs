//! Python exception classes for failed fetches (`http` feature).

use feedparser_rs::http::{FetchError as CoreFetchError, error_chain};
use pyo3::create_exception;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

create_exception!(
    feedparser_rs,
    FetchError,
    PyRuntimeError,
    "A feed could not be fetched. `status` and `url` are `None` unless the server answered with a failure status."
);
create_exception!(
    feedparser_rs,
    HTTPStatusError,
    FetchError,
    "The server answered with a 4xx or 5xx status (`status`, `url`)."
);
create_exception!(
    feedparser_rs,
    BlockedAddressError,
    FetchError,
    "The URL, a redirect hop or a resolved address was rejected by SSRF protection."
);
create_exception!(
    feedparser_rs,
    TooManyRedirectsError,
    FetchError,
    "More redirects than allowed."
);
create_exception!(
    feedparser_rs,
    BodyTooLargeError,
    FetchError,
    "The response body exceeded the size limit (`limit`, in bytes)."
);
create_exception!(
    feedparser_rs,
    InvalidHeaderError,
    FetchError,
    "A request header value was invalid."
);
create_exception!(
    feedparser_rs,
    InvalidURLError,
    FetchError,
    "The URL could not be parsed."
);
create_exception!(
    feedparser_rs,
    TransportError,
    FetchError,
    "Connection, TLS, timeout or other transport failure (`is_timeout`)."
);

/// Adds the fetch exception classes to the module; `status` and `url` default to `None`.
pub fn register_exceptions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let base = py.get_type::<FetchError>();
    base.setattr("status", py.None())?;
    base.setattr("url", py.None())?;
    m.add("FetchError", base)?;
    m.add("HTTPStatusError", py.get_type::<HTTPStatusError>())?;
    m.add("BlockedAddressError", py.get_type::<BlockedAddressError>())?;
    m.add(
        "TooManyRedirectsError",
        py.get_type::<TooManyRedirectsError>(),
    )?;
    m.add("BodyTooLargeError", py.get_type::<BodyTooLargeError>())?;
    m.add("InvalidHeaderError", py.get_type::<InvalidHeaderError>())?;
    m.add("InvalidURLError", py.get_type::<InvalidURLError>())?;
    m.add("TransportError", py.get_type::<TransportError>())?;
    Ok(())
}

/// Builds the exception for `err`, with the variant's data as instance attributes.
pub fn convert_fetch_error(err: &CoreFetchError) -> PyErr {
    let message = format!("HTTP error: {}", error_chain(err));
    let pyerr = match err {
        CoreFetchError::Status { .. } => PyErr::new::<HTTPStatusError, _>(message),
        CoreFetchError::BlockedAddress { .. } => PyErr::new::<BlockedAddressError, _>(message),
        CoreFetchError::TooManyRedirects => PyErr::new::<TooManyRedirectsError, _>(message),
        CoreFetchError::BodyTooLarge { .. } => PyErr::new::<BodyTooLargeError, _>(message),
        CoreFetchError::InvalidHeader { .. } => PyErr::new::<InvalidHeaderError, _>(message),
        CoreFetchError::InvalidUrl(_) => PyErr::new::<InvalidURLError, _>(message),
        CoreFetchError::Transport(_) => PyErr::new::<TransportError, _>(message),
        _ => PyErr::new::<FetchError, _>(message),
    };
    match set_fetch_attributes(&pyerr, err) {
        Ok(()) => pyerr,
        Err(attribute_error) => attribute_error,
    }
}

fn set_fetch_attributes(pyerr: &PyErr, err: &CoreFetchError) -> PyResult<()> {
    Python::attach(|py| {
        let value = pyerr.value(py);
        match err {
            CoreFetchError::Status { status, url } => {
                value.setattr("status", status.as_u16())?;
                value.setattr("url", url)?;
            }
            CoreFetchError::BodyTooLarge { limit } => value.setattr("limit", *limit)?,
            CoreFetchError::Transport(transport) => {
                value.setattr("is_timeout", transport.is_timeout())?;
            }
            _ => {}
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use feedparser_rs::http::HttpStatus;

    #[test]
    fn status_error_carries_status_and_url() -> PyResult<()> {
        Python::initialize();
        let status = HttpStatus::new(503)
            .ok_or_else(|| PyRuntimeError::new_err("503 is a failure status"))?;
        let err = convert_fetch_error(&CoreFetchError::Status {
            status,
            url: "https://example.com/feed.xml".to_string(),
        });
        Python::attach(|py| {
            assert!(err.is_instance_of::<HTTPStatusError>(py));
            assert!(err.is_instance_of::<FetchError>(py));
            let value = err.value(py);
            assert_eq!(value.getattr("status")?.extract::<u16>()?, 503);
            assert_eq!(
                value.getattr("url")?.extract::<String>()?,
                "https://example.com/feed.xml"
            );
            Ok(())
        })
    }

    #[test]
    fn body_too_large_error_carries_the_limit() -> PyResult<()> {
        Python::initialize();
        let err = convert_fetch_error(&CoreFetchError::BodyTooLarge { limit: 4096 });
        Python::attach(|py| {
            assert!(err.is_instance_of::<BodyTooLargeError>(py));
            assert_eq!(err.value(py).getattr("limit")?.extract::<usize>()?, 4096);
            Ok(())
        })
    }

    #[test]
    fn redirect_error_has_no_status() -> PyResult<()> {
        Python::initialize();
        let err = convert_fetch_error(&CoreFetchError::TooManyRedirects);
        Python::attach(|py| {
            register_exceptions(&PyModule::new(py, "probe")?)?;
            assert!(err.is_instance_of::<TooManyRedirectsError>(py));
            assert!(err.value(py).getattr("status")?.is_none());
            Ok(())
        })
    }
}
