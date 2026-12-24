//! Acceptance tests for #780: the examples read their first argument.
//!
//! Runs the example binaries that `cargo test` and `cargo nextest run` build next to the tests.
//! A run filtered to this file builds none, so a missing or stale binary fails the test (#793).

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

#[path = "common/examples.rs"]
mod examples;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use examples::{dep_sources, example, is_stale};

fn run(name: &str, cwd: &Path, args: &[&str]) -> Output {
    Command::new(example(name))
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run the example")
}

fn text(output: &Output) -> String {
    [&output.stdout, &output.stderr]
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .concat()
}

#[test]
fn parse_file_parses_the_given_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let feed = dir.join("example_780.xml");
    std::fs::write(
        &feed,
        "<rss version=\"2.0\"><channel><title>Argument feed 780</title></channel></rss>",
    )
    .expect("write the feed");
    let output = run("parse_file", dir, &[feed.to_str().expect("UTF-8 path")]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(
        text(&output).contains("Argument feed 780"),
        "{}",
        text(&output)
    );
}

#[test]
fn parse_file_fails_on_a_missing_file() {
    let cwd = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = run("parse_file", cwd, &["no/such/feed.xml"]);
    assert!(!output.status.success(), "{}", text(&output));
}

#[test]
fn parse_file_without_argument_runs_the_demo_from_any_directory() {
    let output = run("parse_file", Path::new(env!("CARGO_TARGET_TMPDIR")), &[]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(text(&output).contains("Example 2: Atom Feed"));
}

/// The loopback URL is refused before any request, so the test needs no network.
#[cfg(feature = "http")]
#[test]
fn parse_url_fails_on_the_given_url_without_running_the_demo() {
    let cwd = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = run("parse_url", cwd, &["http://127.0.0.1:1/feed-780"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(
        !text(&output).contains("feeds.bbci.co.uk"),
        "{}",
        text(&output)
    );
}

#[test]
fn dep_info_sources_may_contain_escaped_spaces() {
    assert_eq!(
        dep_sources("/t/examples/a: /my\\ dir/a.rs /src/lib.rs\n"),
        [PathBuf::from("/my dir/a.rs"), PathBuf::from("/src/lib.rs")]
    );
}

#[test]
fn dep_info_sources_keep_windows_paths() {
    assert_eq!(
        dep_sources("C:\\t\\a.exe: C:\\my\\ dir\\a.rs C:\\src\\lib.rs\r\n"),
        [
            PathBuf::from(r"C:\my dir\a.rs"),
            PathBuf::from(r"C:\src\lib.rs")
        ]
    );
}

#[test]
fn a_newer_or_missing_source_makes_the_binary_stale() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let built = SystemTime::now();
    let file = |name: &str, modified: SystemTime| {
        let path = dir.join(name);
        std::fs::File::create(&path)
            .and_then(|file| file.set_modified(modified))
            .expect("write the file");
        path
    };
    let binary = file("binary_793", built);
    let older = file("older_793.rs", built - Duration::from_mins(1));
    let newer = file("newer_793.rs", built + Duration::from_mins(1));
    assert!(!is_stale(&binary, std::slice::from_ref(&older)));
    assert!(is_stale(&binary, &[older, newer]));
    assert!(is_stale(&binary, &[dir.join("gone_793.rs")]));
    assert!(is_stale(&binary, &[]));
}
