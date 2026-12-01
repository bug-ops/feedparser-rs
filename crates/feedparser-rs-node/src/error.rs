use feedparser_rs::FeedError;
#[cfg(feature = "http")]
use feedparser_rs::http::FetchError;
use feedparser_rs::http::error_chain;
#[cfg(feature = "http")]
use napi::{Env, JsValue, Result, bindgen_prelude::Object};
use napi::{Error, Status};

pub fn convert_feed_error(err: FeedError) -> Error {
    match err {
        FeedError::XmlError(msg) => {
            Error::new(Status::InvalidArg, format!("XML parse error: {msg}"))
        }
        FeedError::IoError(msg) => Error::new(Status::GenericFailure, format!("I/O error: {msg}")),
        FeedError::InvalidFormat(msg) => {
            Error::new(Status::InvalidArg, format!("Invalid feed format: {msg}"))
        }
        // `EncodingError` can originate from remote content fetched via `parse_url` (not just
        // caller-supplied bytes), so `InvalidArg` is not always fault-accurate. Kept for parity
        // with the Python binding's `convert_feed_error`, which maps it the same way.
        FeedError::EncodingError(msg) => {
            Error::new(Status::InvalidArg, format!("Encoding error: {msg}"))
        }
        FeedError::Fetch(e) => Error::new(
            Status::GenericFailure,
            format!("HTTP error: {}", error_chain(&e)),
        ),
        FeedError::Unknown(msg) => {
            Error::new(Status::GenericFailure, format!("Unknown error: {msg}"))
        }
        other => Error::new(Status::GenericFailure, other.to_string()),
    }
}

/// The `code` of a rejection for `err`; `ERR_FETCH` covers variants added later.
#[cfg(feature = "http")]
const fn fetch_error_code(err: &FetchError) -> &'static str {
    match err {
        FetchError::Status { .. } => "ERR_HTTP_STATUS",
        FetchError::BlockedAddress { .. } => "ERR_BLOCKED_ADDRESS",
        FetchError::TooManyRedirects => "ERR_TOO_MANY_REDIRECTS",
        FetchError::BodyTooLarge { .. } => "ERR_BODY_TOO_LARGE",
        FetchError::InvalidHeader { .. } => "ERR_INVALID_HEADER",
        FetchError::InvalidUrl(_) => "ERR_INVALID_URL",
        FetchError::Transport(_) => "ERR_TRANSPORT",
        _ => "ERR_FETCH",
    }
}

/// Builds the JS `Error` a failed fetch rejects with.
///
/// `name` is `FetchError`, `code` names the variant, and `status`/`url`, `limit` and
/// `isTimeout` carry the variant's data. Must run on the JS thread.
#[cfg(feature = "http")]
#[expect(
    clippy::cast_precision_loss,
    reason = "a byte limit below 2^53 is represented exactly as a JS number"
)]
fn fetch_rejection(env: Env, err: &FetchError) -> Result<Error> {
    let mut object: Object = env.create_error(Error::new(
        Status::GenericFailure,
        format!("HTTP error: {}", error_chain(err)),
    ))?;
    object.set("name", "FetchError")?;
    object.set("code", fetch_error_code(err))?;
    match err {
        FetchError::Status { status, url } => {
            object.set("status", status.as_u16())?;
            object.set("url", url.as_str())?;
        }
        FetchError::BodyTooLarge { limit } => object.set("limit", *limit as f64)?,
        FetchError::Transport(transport) => object.set("isTimeout", transport.is_timeout())?,
        _ => {}
    }
    Ok(Error::from_unknown_without_coercion(object.to_unknown()))
}

/// Converts `err` for a Promise rejection, giving fetch failures their typed fields.
#[cfg(feature = "http")]
pub fn rejection(env: Env, err: FeedError) -> Error {
    if let FeedError::Fetch(fetch) = &err {
        return fetch_rejection(env, fetch).unwrap_or_else(|build_failure| build_failure);
    }
    convert_feed_error(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_format_and_input_errors_to_invalid_arg() {
        let cases = [
            FeedError::InvalidFormat("not a feed".to_string()),
            FeedError::EncodingError("bad charset".to_string()),
        ];
        for case in cases {
            assert_eq!(convert_feed_error(case).status, Status::InvalidArg);
        }
    }

    #[test]
    fn maps_io_and_unknown_errors_to_generic_failure() {
        let cases = [
            FeedError::IoError(std::io::Error::other("disk full")),
            FeedError::Unknown("mystery".to_string()),
        ];
        for case in cases {
            assert_eq!(convert_feed_error(case).status, Status::GenericFailure);
        }
    }

    #[cfg(feature = "http")]
    #[test]
    fn fetch_errors_map_to_generic_failure_and_distinct_codes() {
        use feedparser_rs::SsrfRejection;
        use feedparser_rs::http::HttpStatus;

        let status = FetchError::Status {
            status: HttpStatus::new(503).expect("503 is a failure status"),
            url: "https://example.com/".to_string(),
        };
        let cases = [
            (status, "ERR_HTTP_STATUS"),
            (
                FetchError::BlockedAddress {
                    reason: SsrfRejection::MissingHost,
                },
                "ERR_BLOCKED_ADDRESS",
            ),
            (FetchError::TooManyRedirects, "ERR_TOO_MANY_REDIRECTS"),
            (FetchError::BodyTooLarge { limit: 1 }, "ERR_BODY_TOO_LARGE"),
            (
                feedparser_rs::http::validate_url("not a url").expect_err("not a URL"),
                "ERR_INVALID_URL",
            ),
        ];
        for (fetch, code) in cases {
            assert_eq!(fetch_error_code(&fetch), code);
            let err = convert_feed_error(FeedError::Fetch(fetch));
            assert_eq!(err.status, Status::GenericFailure);
        }
    }

    #[test]
    fn preserves_error_message() {
        let err = convert_feed_error(FeedError::InvalidFormat("not a feed".to_string()));
        assert_eq!(err.reason, "Invalid feed format: not a feed");
    }
}
