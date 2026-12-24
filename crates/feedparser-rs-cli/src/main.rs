//! `fprs`: a command line feed reader that prints one bounded JSON document per run.
//!
//! Fetching, parsing and sanitization are those of `feedparser-rs`, including its SSRF protection
//! and parser limits; this crate only selects, converts and bounds what it prints. The contract is
//! `specs/cli/spec.md`.

#![forbid(unsafe_code)]

mod error;
mod id;
mod output;
mod source;
mod text;

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};

use crate::error::CliError;
use crate::source::{Source, Validators};

#[derive(Debug, Parser)]
#[command(
    name = "fprs",
    version,
    about = "Read RSS, Atom and JSON feeds as bounded JSON",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List the entries of a feed
    Fetch {
        /// An http(s) URL, a file path, or `-` for standard input
        source: OsString,
        /// Number of entries to return, 0 to 100
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(0..=100))]
        limit: u8,
        /// `etag` of an earlier fetch of the same URL
        #[arg(long, allow_hyphen_values = true)]
        etag: Option<String>,
        /// `modified` of an earlier fetch of the same URL
        #[arg(long, allow_hyphen_values = true)]
        modified: Option<String>,
    },
    /// Print one entry as plain text
    Show {
        /// An http(s) URL, a file path, or `-` for standard input
        source: OsString,
        /// Entry id printed by `fetch`
        #[arg(long)]
        id: String,
        /// Longest text to print, 1 to 12000 characters
        #[arg(long, default_value_t = 4000, value_parser = clap::value_parser!(u16).range(1..=12000))]
        max_chars: u16,
    },
}

/// Runs `command` and returns the document to print.
fn run(command: Command) -> Result<String, CliError> {
    match command {
        Command::Fetch {
            source,
            limit,
            etag,
            modified,
        } => {
            let feed = Source::parse(&source)?.load(&Validators { etag, modified })?;
            output::fetch(&feed, usize::from(limit))
        }
        Command::Show {
            source,
            id,
            max_chars,
        } => {
            let feed = Source::parse(&source)?.load(&Validators::default())?;
            output::show(&feed, &id, usize::from(max_chars))
        }
    }
}

/// Writes `text` to `out`. A reader that has gone away is not a failure; any other error is,
/// since the document is lost or cut short.
fn deliver(mut out: impl Write, text: &str) -> io::Result<()> {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error),
        _ => Ok(()),
    }
}

/// Prints `text` and returns `status`, or 1 when stdout cannot be written.
fn emit(text: &str, status: ExitCode) -> ExitCode {
    match deliver(io::stdout().lock(), text) {
        Ok(()) => status,
        Err(error) => {
            // Nothing is left to report to when stderr fails too.
            drop(writeln!(
                io::stderr(),
                "fprs: cannot write the result: {error}"
            ));
            ExitCode::FAILURE
        }
    }
}

fn fail(error: &CliError) -> ExitCode {
    emit(
        &output::failure(error),
        ExitCode::from(error.code().exit_status()),
    )
}

fn main() -> ExitCode {
    match Cli::try_parse() {
        Ok(cli) => match run(cli.command) {
            Ok(document) => emit(&document, ExitCode::SUCCESS),
            Err(error) => fail(&error),
        },
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            emit(&error.render().to_string(), ExitCode::SUCCESS)
        }
        Err(error) => fail(&CliError::Usage(error.render().to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::assert_matches;

    /// Fails every write with one kind of error.
    struct Failing(io::ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_closed_pipe_is_the_only_ignored_write_error() {
        assert_matches!(deliver(Failing(io::ErrorKind::BrokenPipe), "x"), Ok(()));
        assert_matches!(deliver(Failing(io::ErrorKind::StorageFull), "x"), Err(_));
    }

    #[test]
    fn validators_may_start_with_a_hyphen() {
        let cli = Cli::try_parse_from(["fprs", "fetch", "u", "--etag", "-a", "--modified", "-1"])
            .map_err(|error| error.to_string());

        assert_matches!(
            cli,
            Ok(Cli {
                command: Command::Fetch { etag: Some(etag), modified: Some(modified), .. }
            }) if etag == "-a" && modified == "-1"
        );
    }
}
