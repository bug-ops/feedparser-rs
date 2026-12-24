//! Where a feed comes from, and loading it within the input bound.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;

use feedparser_rs::util::sanitize::sanitize_feed;
use feedparser_rs::{
    ParseOptions, ParsedFeed, ParserLimits, parse_url_with_options, parse_with_options,
};

use crate::error::CliError;
use crate::text::keep_block_boundaries;

/// Largest feed read from any source.
pub const MAX_INPUT_BYTES: usize = 32 * 1024 * 1024;

/// The `SOURCE` argument.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Stdin,
    Url(String),
    Path(PathBuf),
}

/// HTTP validators of an earlier fetch.
#[derive(Debug, Default)]
pub struct Validators {
    pub etag: Option<String>,
    pub modified: Option<String>,
}

impl Source {
    /// `-` is standard input, `http://` and `https://` are URLs, any other `scheme://` is
    /// refused, and the rest are paths.
    pub fn parse(argument: &OsStr) -> Result<Self, CliError> {
        let Some(text) = argument.to_str() else {
            return Ok(Self::Path(argument.into()));
        };
        if text == "-" {
            return Ok(Self::Stdin);
        }
        let starts = |prefix: &str| {
            text.get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        };
        if starts("http://") || starts("https://") {
            Ok(Self::Url(text.to_string()))
        } else if text.contains("://") {
            Err(CliError::Usage(
                "only http and https URLs are supported".to_string(),
            ))
        } else {
            Ok(Self::Path(text.into()))
        }
    }

    /// Reads, parses and sanitizes the feed. Validators make sense for a URL only.
    pub fn load(&self, validators: &Validators) -> Result<ParsedFeed, CliError> {
        let limits = ParserLimits::default().with_max_feed_size_bytes(MAX_INPUT_BYTES);
        // Sanitizing comes after the renaming, so that it sees the block tags.
        let options = ParseOptions::default()
            .with_limits(limits)
            .with_sanitize_html(false);
        let mut feed = self.read(validators, &options)?;
        keep_block_boundaries(&mut feed);
        sanitize_feed(&mut feed, &limits);
        Ok(feed)
    }

    fn read(
        &self,
        validators: &Validators,
        options: &ParseOptions,
    ) -> Result<ParsedFeed, CliError> {
        let Validators { etag, modified } = validators;
        if !matches!(self, Self::Url(_)) && (etag.is_some() || modified.is_some()) {
            return Err(CliError::Usage(
                "--etag and --modified need a URL source".to_string(),
            ));
        }
        match self {
            Self::Url(url) => Ok(parse_url_with_options(
                url,
                etag.as_deref(),
                modified.as_deref(),
                None,
                options,
            )?),
            Self::Stdin => parse_from(io::stdin().lock(), options),
            Self::Path(path) => parse_from(File::open(path).map_err(CliError::Io)?, options),
        }
    }
}

fn parse_from(reader: impl Read, options: &ParseOptions) -> Result<ParsedFeed, CliError> {
    let data = read_bounded(reader, MAX_INPUT_BYTES)?;
    Ok(parse_with_options(&data, options)?)
}

/// Reads at most one byte past `max`, so that an endless input ends.
fn read_bounded(reader: impl Read, max: usize) -> Result<Vec<u8>, CliError> {
    let mut data = Vec::new();
    reader
        .take(max as u64 + 1)
        .read_to_end(&mut data)
        .map_err(CliError::Io)?;
    if data.len() > max {
        return Err(CliError::TooLarge);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::assert_matches;

    fn parse(argument: &str) -> Result<Source, CliError> {
        Source::parse(OsStr::new(argument))
    }

    #[test]
    fn the_scheme_decides_the_kind() {
        assert_eq!(parse("-").unwrap(), Source::Stdin);
        assert_matches!(parse("HTTPS://example.com/f"), Ok(Source::Url(_)));
        assert_matches!(parse("feed.xml"), Ok(Source::Path(_)));
        assert_matches!(parse("http:/x"), Ok(Source::Path(_)));
        assert_matches!(parse("ftp://example.com/f"), Err(CliError::Usage(_)));
    }

    #[test]
    fn input_over_the_bound_is_rejected() {
        assert_eq!(read_bounded(&b"abc"[..], 3).unwrap(), b"abc");
        assert_matches!(read_bounded(&b"abcd"[..], 3), Err(CliError::TooLarge));
        assert_matches!(read_bounded(io::repeat(0), 8), Err(CliError::TooLarge));
    }
}
