//! Failures of a run and how they are reported: one code, one exit status.

use std::io;

use feedparser_rs::FeedError;
use feedparser_rs::http::{FetchError, error_chain};
use serde::Serialize;

use crate::source::MAX_INPUT_BYTES;

/// The `error.code` member of a failure document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    HttpStatus,
    BlockedAddress,
    TooManyRedirects,
    TooLarge,
    Timeout,
    Transport,
    Io,
    Usage,
    NothingExtractable,
    EntryNotFound,
    Parse,
}

impl ErrorCode {
    /// 1 when the source could not be read, 2 for a wrong invocation, 3 when what was read does
    /// not give what was asked for.
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::HttpStatus
            | Self::BlockedAddress
            | Self::TooManyRedirects
            | Self::TooLarge
            | Self::Timeout
            | Self::Transport
            | Self::Io => 1,
            Self::Usage => 2,
            Self::NothingExtractable | Self::EntryNotFound | Self::Parse => 3,
        }
    }
}

/// Why a run failed.
#[derive(Debug)]
pub enum CliError {
    Usage(String),
    Fetch(FetchError),
    /// Reading a file or standard input failed.
    Io(io::Error),
    /// A file or standard input over [`MAX_INPUT_BYTES`].
    TooLarge,
    /// A broken document with no feed and no entries; holds the parser's reason.
    NothingExtractable(Option<String>),
    /// No entry has the given id.
    EntryNotFound(String),
    Parse(FeedError),
}

impl From<FeedError> for CliError {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Fetch(error) => Self::Fetch(error),
            other => Self::Parse(other),
        }
    }
}

impl CliError {
    /// The `error.code` of this failure, which also decides the exit status.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Usage(_) => ErrorCode::Usage,
            Self::Fetch(error) => match error {
                FetchError::Status { .. } => ErrorCode::HttpStatus,
                FetchError::BlockedAddress { .. } => ErrorCode::BlockedAddress,
                FetchError::TooManyRedirects => ErrorCode::TooManyRedirects,
                FetchError::BodyTooLarge { .. } => ErrorCode::TooLarge,
                FetchError::InvalidUrl(_) | FetchError::InvalidHeader { .. } => ErrorCode::Usage,
                FetchError::Transport(transport) if transport.is_timeout() => ErrorCode::Timeout,
                _ => ErrorCode::Transport,
            },
            Self::Io(_) => ErrorCode::Io,
            Self::TooLarge => ErrorCode::TooLarge,
            Self::NothingExtractable(_) => ErrorCode::NothingExtractable,
            Self::EntryNotFound(_) => ErrorCode::EntryNotFound,
            Self::Parse(_) => ErrorCode::Parse,
        }
    }

    /// The HTTP status of an `http_status` failure.
    pub const fn status(&self) -> Option<u16> {
        match self {
            Self::Fetch(FetchError::Status { status, .. }) => Some(status.as_u16()),
            _ => None,
        }
    }

    /// Why the run failed, for reading. It may quote the feed or the server: clean and cap
    /// it before printing.
    pub fn message(&self) -> String {
        match self {
            Self::Usage(message) => message.clone(),
            Self::Fetch(error) => error_chain(error),
            Self::Io(error) => format!("cannot read the input: {}", error_chain(error)),
            Self::TooLarge => format!("the input exceeds {MAX_INPUT_BYTES} bytes"),
            Self::NothingExtractable(reason) => reason
                .clone()
                .unwrap_or_else(|| "the document holds no feed".to_string()),
            Self::EntryNotFound(id) => format!("no entry has the id {id}"),
            Self::Parse(error) => error_chain(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use feedparser_rs::FeedHttpClient;
    use feedparser_rs::http::{HeaderField, HttpStatus, validate_url};
    use std::time::Duration;

    fn expect(error: FetchError, code: ErrorCode, exit: u8) {
        let error = CliError::from(FeedError::Fetch(error));
        assert_eq!(error.code(), code, "{}", error.message());
        assert_eq!(error.code().exit_status(), exit);
    }

    #[test]
    fn every_fetch_error_variant_has_a_code() {
        let status = HttpStatus::new(404).unwrap();
        let url = "http://example.com/".to_string();
        expect(FetchError::Status { status, url }, ErrorCode::HttpStatus, 1);
        expect(
            validate_url("http://127.0.0.1/").unwrap_err(),
            ErrorCode::BlockedAddress,
            1,
        );
        expect(FetchError::TooManyRedirects, ErrorCode::TooManyRedirects, 1);
        expect(
            FetchError::BodyTooLarge { limit: 1 },
            ErrorCode::TooLarge,
            1,
        );
        expect(
            FetchError::InvalidHeader {
                name: HeaderField::IfNoneMatch,
            },
            ErrorCode::Usage,
            2,
        );
        expect(validate_url("not a url").unwrap_err(), ErrorCode::Usage, 2);
    }

    #[test]
    fn a_failed_lookup_is_a_transport_error() {
        // `.invalid` never resolves (RFC 2606), so this needs no network.
        let error = feedparser_rs::parse_url("http://feed.invalid/", None, None, None).unwrap_err();
        assert_eq!(CliError::from(error).code(), ErrorCode::Transport);
    }

    #[test]
    fn a_timed_out_request_is_a_timeout_error() {
        // A zero timeout expires before the name is looked up, so this needs no network.
        let client = FeedHttpClient::new().unwrap().with_timeout(Duration::ZERO);
        let error = client
            .get("http://feed.invalid/", None, None, None)
            .err()
            .unwrap();
        assert_eq!(CliError::from(error).code(), ErrorCode::Timeout);
    }

    #[test]
    fn only_a_failure_status_is_reported() {
        let status = HttpStatus::new(503).unwrap();
        let error = CliError::Fetch(FetchError::Status {
            status,
            url: String::new(),
        });
        assert_eq!(error.status(), Some(503));
        assert_eq!(CliError::TooLarge.status(), None);
    }

    #[test]
    fn other_feed_errors_are_parse_errors() {
        let error = CliError::from(FeedError::InvalidFormat("x".to_string()));
        assert_eq!(error.code(), ErrorCode::Parse);
        assert_eq!(error.code().exit_status(), 3);
    }
}
