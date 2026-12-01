//! Asynchronous URL fetching: the blocking core fetch runs on the libuv thread pool.

use crate::error::rejection;
use crate::{ParseOptions, ParsedFeed};
use feedparser_rs::{self as core, FeedError, ParsedFeed as CoreParsedFeed};
use napi::{Env, Error, Result, Task};

/// One `parseUrl` / `parseUrlWithOptions` call.
///
/// Invalid options are reported as a rejection from `compute` instead of a synchronous
/// throw, so a call always returns a Promise.
pub struct ParseUrlTask {
    url: String,
    etag: Option<String>,
    modified: Option<String>,
    user_agent: Option<String>,
    options: core::ParseOptions,
    invalid_options: Option<Error>,
}

impl ParseUrlTask {
    pub fn new(
        url: String,
        etag: Option<String>,
        modified: Option<String>,
        user_agent: Option<String>,
        options: Option<ParseOptions>,
    ) -> Self {
        let (options, invalid_options) = match options.unwrap_or_default().into_core() {
            Ok(options) => (options, None),
            Err(error) => (core::ParseOptions::default(), Some(error)),
        };
        Self {
            url,
            etag,
            modified,
            user_agent,
            options,
            invalid_options,
        }
    }
}

impl Task for ParseUrlTask {
    type Output = std::result::Result<CoreParsedFeed, FeedError>;
    type JsValue = ParsedFeed;

    fn compute(&mut self) -> Result<Self::Output> {
        if let Some(error) = self.invalid_options.take() {
            return Err(error);
        }
        Ok(core::parse_url_with_options(
            &self.url,
            self.etag.as_deref(),
            self.modified.as_deref(),
            self.user_agent.as_deref(),
            &self.options,
        ))
    }

    fn resolve(&mut self, env: Env, output: Self::Output) -> Result<Self::JsValue> {
        output
            .map(ParsedFeed::from)
            .map_err(|error| rejection(env, error))
    }
}
