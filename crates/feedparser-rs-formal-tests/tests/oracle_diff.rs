//! Differential test: the SSRF classifier against the Lean model (`formal/ORACLE.md`).
//!
//! The public surface is `http::validate_url`, so addresses and host names go in as URLs.
//! `resolve` and `v4_runs` need private functions and are compared inside the core crate.
//! The tests are ignored by default: build the oracle with `lake build` in `formal/`, then run
//! `cargo nextest run -p feedparser-rs-formal-tests --run-ignored all`. `FORMAL_ORACLE` overrides
//! the oracle path and `PROPTEST_CASES` the number of generated cases.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]
#![expect(clippy::panic, reason = "a broken oracle must fail the test")]

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use feedparser_rs::SsrfRejection;
use feedparser_rs::http::{FetchError, validate_url};
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{Value, json};
use url::{Host, Url};

/// Inputs on which Rust and the model once disagreed: `(op, JSON input)`, kept forever.
const REGRESSIONS: &[(&str, &str)] = &[
    // 6to4 form of 127.0.0.1 (#748).
    (
        "classify_v6",
        r#"{"ip":"20027f00000100000000000000000000"}"#,
    ),
    // Site-local `fec0::1` and the IPv4-translated `::ffff:0:7f00:1` (#748).
    (
        "classify_v6",
        r#"{"ip":"fec00000000000000000000000000001"}"#,
    ),
    (
        "classify_v6",
        r#"{"ip":"0000000000000000ffff00007f000001"}"#,
    ),
];

/// Blocks of the model that are not registry rows, as `(prefix, length)`.
const EXTRA_V4: &[(u32, u32)] = &[(0xA9FE_A9FE, 32), (0xE000_0000, 4), (0xF000_0000, 4)];
const EXTRA_V6: &[(u128, u32)] = &[(0xFEC0 << 112, 10), (0xFF00 << 112, 8)];

/// A running oracle process, killed when dropped.
struct Oracle {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Oracle {
    fn spawn() -> Self {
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
            .unwrap_or_else(|err| {
                panic!(
                    "cannot start the Lean oracle at {}: {err}; run `lake build` in formal/",
                    path.display()
                )
            });
        let stdin = child.stdin.take().expect("oracle stdin is piped");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout is piped"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    /// Runs `op` on the model; an oracle error fails the test.
    fn call(&mut self, op: &str, input: &Value) -> Value {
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
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The rejection text of Rust, `None` when the URL is accepted.
fn rejection(url: &str) -> Option<String> {
    match validate_url(url) {
        Ok(_) => None,
        Err(FetchError::BlockedAddress { reason }) => {
            assert!(
                matches!(
                    reason,
                    SsrfRejection::ReservedIp { .. } | SsrfRejection::BlockedHost { .. }
                ),
                "unexpected rejection of {url}: {reason}"
            );
            Some(reason.to_string())
        }
        Err(other) => panic!("{url} is not comparable: {other}"),
    }
}

fn text<'a>(verdict: &'a Value, key: &str) -> Option<&'a str> {
    verdict.get(key).and_then(Value::as_str)
}

/// The `Display` text Rust must produce for the model's verdict on `address`.
fn expected_address(verdict: &Value, address: &str) -> Option<String> {
    if verdict.is_null() {
        return None;
    }
    let label = text(verdict, "label").expect("verdict has a label");
    let ip = verdict["embedded_v4"].as_u64().map_or_else(
        || address.to_string(),
        |v4| Ipv4Addr::from(u32::try_from(v4).expect("IPv4 fits u32")).to_string(),
    );
    let range = text(verdict, "range").map_or_else(String::new, |range| format!(" ({range})"));
    Some(format!("{label} not allowed: {ip}{range}"))
}

fn check_v4(oracle: &mut Oracle, ip: u32) -> Result<(), TestCaseError> {
    let address = Ipv4Addr::from(ip);
    let verdict = oracle.call("classify_v4", &json!({ "ip": ip }));
    prop_assert_eq!(
        rejection(&format!("http://{address}/")),
        expected_address(&verdict, &address.to_string()),
        "classify_v4 {}",
        address
    );
    Ok(())
}

fn check_v6(oracle: &mut Oracle, ip: u128) -> Result<(), TestCaseError> {
    let address = Ipv6Addr::from(ip);
    let verdict = oracle.call("classify_v6", &json!({ "ip": format!("{ip:032x}") }));
    prop_assert_eq!(
        rejection(&format!("http://[{address}]/")),
        expected_address(&verdict, &address.to_string()),
        "classify_v6 {}",
        address
    );
    Ok(())
}

/// Compares a host name; inputs `url` does not treat as a domain are skipped.
fn check_host(oracle: &mut Oracle, raw: &str) -> Result<(), TestCaseError> {
    let url = format!("http://{raw}/");
    let Ok(parsed) = Url::parse(&url) else {
        return Ok(());
    };
    let Some(Host::Domain(host)) = parsed.host() else {
        return Ok(());
    };
    let verdict = oracle.call("host", &json!({ "host": host }));
    let expected = text(&verdict, "label").map(|label| format!("{label} not allowed: {host}"));
    prop_assert_eq!(rejection(&url), expected, "host {:?}", host);
    Ok(())
}

/// IPv6 forms that carry the IPv4 address `v4`, and `rest` filling the free bits of 6to4.
fn embeddings(v4: u32, rest: u128) -> [u128; 5] {
    let low = u128::from(v4);
    [
        low,
        (0xFFFF << 32) | low,
        (0xFFFF << 48) | low,
        (0x0064_FF9B << 96) | low,
        (0x2002 << 112) | (low << 80) | (rest & ((1 << 80) - 1)),
    ]
}

/// Prefixes and their lengths.
type Blocks<T> = Vec<(T, u32)>;

/// The registry rows of the model.
fn registry(oracle: &mut Oracle) -> (Blocks<u32>, Blocks<u128>) {
    let rows = oracle.call("registry", &Value::Null);
    let len = |row: &Value| u32::try_from(row["len"].as_u64().expect("len")).expect("len fits");
    let v4 = rows["v4"]
        .as_array()
        .expect("v4 rows")
        .iter()
        .map(|row| {
            let prefix = row["prefix"].as_u64().expect("IPv4 prefix");
            (u32::try_from(prefix).expect("IPv4 fits u32"), len(row))
        })
        .collect();
    let v6 = rows["v6"]
        .as_array()
        .expect("v6 rows")
        .iter()
        .map(|row| {
            let prefix = row["prefix"].as_str().expect("IPv6 prefix");
            (
                u128::from_str_radix(prefix, 16).expect("hex prefix"),
                len(row),
            )
        })
        .collect();
    (v4, v6)
}

/// First and last address of the block and the neighbour on each side.
fn edges_v4((prefix, len): (u32, u32)) -> [u32; 4] {
    let last = prefix | u32::MAX.checked_shr(len).unwrap_or(0);
    [prefix.wrapping_sub(1), prefix, last, last.wrapping_add(1)]
}

fn edges_v6((prefix, len): (u128, u32)) -> [u128; 4] {
    let last = prefix | u128::MAX.checked_shr(len).unwrap_or(0);
    [prefix.wrapping_sub(1), prefix, last, last.wrapping_add(1)]
}

/// Fails with the shrunk counterexample when Rust and the model disagree on a generated input.
fn agree<S: Strategy>(
    inputs: &S,
    check: impl Fn(&mut Oracle, S::Value) -> Result<(), TestCaseError>,
) {
    let oracle = RefCell::new(Oracle::spawn());
    let mut runner = TestRunner::new(Config::default());
    let result = runner.run(inputs, |input| check(&mut oracle.borrow_mut(), input));
    if let Err(failure) = result {
        panic!("Rust and the Lean model disagree: {failure}");
    }
}

fn any_v4() -> impl Strategy<Value = u32> {
    let listed = prop::sample::select(vec![
        0x0000_0000_u32,
        0x0A00_0000,
        0x6440_0000,
        0x7F00_0000,
        0xA9FE_0000,
        0xAC10_0000,
        0xC000_0000,
        0xC0A8_0000,
        0xC612_0000,
        0xE000_0000,
    ]);
    prop_oneof![
        any::<u32>(),
        (listed, any::<u16>()).prop_map(|(prefix, host)| prefix | u32::from(host)),
    ]
}

fn any_v6() -> impl Strategy<Value = u128> {
    let listed = prop::sample::select(vec![
        0_u128,
        0x0064_FF9B_0001 << 80,
        0x0100 << 112,
        0x2001 << 112,
        0x2001_0DB8 << 96,
        0x2620_004F_8000 << 80,
        0x3FFF << 112,
        0x5F00 << 112,
        0xFC00 << 112,
        0xFE80 << 112,
        0xFEC0 << 112,
        0xFF00 << 112,
    ]);
    prop_oneof![
        any::<u128>(),
        (listed, any::<u128>(), 16_u32..128).prop_map(|(prefix, host, len)| prefix | (host >> len)),
        (any_v4(), any::<u128>(), 0_usize..5)
            .prop_map(|(v4, rest, form)| embeddings(v4, rest)[form]),
    ]
}

fn any_host() -> impl Strategy<Value = String> {
    let listed = prop::sample::select(vec![
        "localhost",
        "localhost.localdomain",
        "local",
        "internal",
        "intranet",
        "corp",
        "home",
        "lan",
        "metadata",
        "metadata.google.internal",
        "metadata.azure.com",
        "example.com",
    ]);
    prop_oneof![
        (
            "([a-zA-Z0-9-]{1,8}\\.){0,2}",
            listed,
            "\\.{0,3}",
            any::<u64>()
        )
            .prop_map(|(prefix, name, dots, mask)| {
                let cased: String = name
                    .chars()
                    .enumerate()
                    .map(|(i, c)| {
                        if mask >> (i % 64) & 1 == 1 {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        }
                    })
                    .collect();
                format!("{prefix}{cased}{dots}")
            }),
        "[a-z0-9.-]{1,30}",
    ]
}

#[test]
#[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
fn classify_v4_agrees_with_the_model() {
    agree(&any_v4(), check_v4);
}

#[test]
#[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
fn classify_v6_agrees_with_the_model() {
    agree(&any_v6(), check_v6);
}

#[test]
#[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
fn host_agrees_with_the_model() {
    agree(&any_host(), |oracle, host| check_host(oracle, &host));
}

#[test]
#[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
fn block_boundaries_agree_with_the_model() {
    let mut oracle = Oracle::spawn();
    let (mut v4, mut v6) = registry(&mut oracle);
    v4.extend_from_slice(EXTRA_V4);
    v6.extend_from_slice(EXTRA_V6);
    for ip in v4.into_iter().flat_map(edges_v4) {
        check_v4(&mut oracle, ip).expect("IPv4 boundary");
        for embedded in embeddings(ip, 0) {
            check_v6(&mut oracle, embedded).expect("embedded IPv4 boundary");
        }
    }
    for ip in v6.into_iter().flat_map(edges_v6) {
        check_v6(&mut oracle, ip).expect("IPv6 boundary");
    }
}

#[test]
#[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
fn regressions_agree_with_the_model() {
    let mut oracle = Oracle::spawn();
    for (op, input) in REGRESSIONS {
        let input: Value = serde_json::from_str(input).expect("regression input is JSON");
        let ip = input["ip"].as_str();
        match (*op, ip) {
            ("classify_v6", Some(ip)) => {
                let ip = u128::from_str_radix(ip, 16).expect("hex address");
                check_v6(&mut oracle, ip).expect("regression");
            }
            _ => panic!("no comparison for the regression op {op}"),
        }
    }
}
