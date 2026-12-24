//! Acceptance tests for the two address forms added to #748: site-local `fec0::/10` and
//! IPv4-translated `::ffff:0:a.b.c.d`.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use feedparser_rs::http::validate_url;

/// Asserts that `url` is rejected with exactly the rule text `expected`.
fn assert_rejected(url: &str, expected: &str) {
    let message = validate_url(url).expect_err(url).to_string();
    assert!(message.ends_with(expected), "{url}: {message}");
}

#[test]
fn test_validate_url_site_local_range_is_rejected() {
    for address in [
        "fec0::",
        "fec0::1",
        "feff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    ] {
        assert_rejected(
            &format!("http://[{address}]/"),
            &format!("IPv6 site-local address not allowed: {address} (fec0::/10)"),
        );
    }
}

#[test]
fn test_validate_url_after_site_local_is_multicast() {
    assert_rejected(
        "http://[ff00::]/",
        "IPv6 multicast address not allowed: ff00:: (ff00::/8)",
    );
}

#[test]
fn test_validate_url_translated_form_is_judged_by_its_ipv4() {
    assert_rejected(
        "http://[::ffff:0:7f00:1]/",
        "Loopback address not allowed: 127.0.0.1",
    );
    assert_rejected(
        "http://[::ffff:0:a00:1]/",
        "Private IP address not allowed: 10.0.0.1 (RFC 1918)",
    );
    assert!(validate_url("http://[::ffff:0:808:808]/").is_ok());
}
