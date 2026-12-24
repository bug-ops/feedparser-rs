//! Acceptance tests for #790: the examples that read fixtures run from any directory.
//!
//! Runs the example binaries built next to the tests; build them with `cargo build --examples`.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn example(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .expect("test binary path")
        .ancestors()
        .map(|dir| dir.join("examples").join(&file))
        .find(|path| path.is_file())
        .expect("example binary; build it with `cargo build --examples`")
}

fn command(name: &str) -> Command {
    let mut command = Command::new(example(name));
    command.current_dir(env!("CARGO_TARGET_TMPDIR"));
    command
}

#[test]
fn podcast_feed_runs_from_another_directory() {
    let output = command("podcast_feed").output().expect("run the example");
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Episodes ("));
}

/// Stops the example once its fixture part is printed, before its network part.
#[test]
fn error_handling_reads_its_fixture_from_another_directory() {
    let mut child = command("error_handling")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the example");
    let stdout = child.stdout.take().expect("stdout is piped");
    let parsed = BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .any(|line| line.starts_with("Entries found:"));
    child.kill().expect("stop the example");
    child.wait().expect("reap the example");
    assert!(parsed, "the fixture was not parsed");
}
