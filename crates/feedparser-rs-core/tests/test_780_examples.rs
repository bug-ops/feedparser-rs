//! Acceptance tests for #780: the examples read their first argument.
//!
//! Runs the example binaries that `cargo test` and `cargo nextest run` build next to the tests.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Looks above the test binary, whose depth depends on the Cargo build layout.
fn example(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .expect("test binary path")
        .ancestors()
        .map(|dir| dir.join("examples").join(&file))
        .find(|path| path.is_file())
        .expect("example binary; build it with `cargo build --examples`")
}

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
