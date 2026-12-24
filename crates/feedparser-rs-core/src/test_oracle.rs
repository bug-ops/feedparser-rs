//! Client of the Lean oracle (`formal/ORACLE.md`) for differential tests of private functions.
//! The public surface is compared in the `feedparser-rs-formal-tests` crate.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// A running oracle process, killed when dropped.
pub struct Oracle {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Oracle {
    /// Starts `FORMAL_ORACLE`, or the binary `lake build` writes in `formal/`.
    pub fn spawn() -> Self {
        let path = std::env::var_os("FORMAL_ORACLE").map_or_else(
            || {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../formal/.lake/build/bin/oracle")
            },
            PathBuf::from,
        );
        let mut child = Command::new(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|err| panic!("cannot start the oracle at {}: {err}", path.display()));
        let stdin = child.stdin.take().expect("oracle stdin is piped");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout is piped"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    /// Runs `op` on the model; an oracle error fails the test.
    pub fn call(&mut self, op: &str, input: &Value) -> Value {
        let request = json!({ "op": op, "input": input });
        writeln!(self.stdin, "{request}").expect("write to the oracle");
        self.stdin.flush().expect("flush the oracle's stdin");
        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .expect("read from the oracle");
        let mut reply: Value = serde_json::from_str(&line).expect("the oracle replies with JSON");
        let Some(output) = reply.get_mut("ok") else {
            panic!("oracle rejected {request}: {reply}");
        };
        output.take()
    }
}

impl Drop for Oracle {
    fn drop(&mut self) {
        // The test is over; a process that is already gone needs no cleanup.
        drop(self.child.kill());
        drop(self.child.wait());
    }
}
