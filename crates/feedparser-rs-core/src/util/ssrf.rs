//! Server-Side Request Forgery (SSRF) validation shared by the HTTP fetcher
//! and `xml:base` URL resolution.
//!
//! This module is the single source of truth for what counts as a "safe"
//! destination (public host, no loopback/private/link-local/metadata
//! address). It has no dependency on the `http` feature so it is always
//! compiled, letting [`crate::util::base_url`] reuse it even when the
//! `reqwest`-based HTTP client is disabled.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// Localhost variations that should be blocked.
const LOCALHOST_VARIANTS: &[&str] = &[
    "localhost",
    "localhost.localdomain",
    "127.0.0.1",
    "::1",
    "[::1]",
];

/// Internal TLDs that should be blocked.
const INTERNAL_TLDS: &[&str] = &[
    ".local",
    ".localhost",
    ".internal",
    ".intranet",
    ".corp",
    ".home",
    ".lan",
];

/// Cloud metadata endpoints that should be blocked.
const METADATA_DOMAINS: &[&str] = &[
    "metadata.google.internal",
    "169.254.169.254",
    "metadata",
    "metadata.azure.com",
];

/// The SSRF rule that matched a rejected address (opaque).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsrfRule {
    label: &'static str,
    range: Option<&'static str>,
}

/// Why SSRF protection rejected a URL, redirect hop or resolved address.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SsrfRejection {
    /// Scheme other than `http`/`https`.
    UnsupportedScheme {
        /// The rejected scheme.
        scheme: String,
    },
    /// URL without a host.
    MissingHost,
    /// Reserved IP literal or resolved address.
    ReservedIp {
        /// The rejected address.
        ip: IpAddr,
        /// The rule that matched.
        rule: SsrfRule,
    },
    /// Blocked host name.
    BlockedHost {
        /// The rejected host.
        host: String,
        /// The rule that matched.
        rule: SsrfRule,
    },
    /// DNS resolution produced no public address (possible DNS rebinding).
    #[cfg(feature = "http")]
    NoPublicAddress {
        /// The host that was resolved.
        host: String,
    },
}

impl fmt::Display for SsrfRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedScheme { scheme } => write!(
                f,
                "Unsupported URL scheme '{scheme}': only 'http' and 'https' are allowed"
            ),
            Self::MissingHost => f.write_str("URL must have a host"),
            Self::ReservedIp { ip, rule } => {
                write!(f, "{} not allowed: {ip}", rule.label)?;
                rule.range.map_or(Ok(()), |range| write!(f, " ({range})"))
            }
            Self::BlockedHost { host, rule } => write!(f, "{} not allowed: {host}", rule.label),
            #[cfg(feature = "http")]
            Self::NoPublicAddress { host } => write!(
                f,
                "DNS resolution for '{host}' returned no public IP addresses \
                 (possible DNS rebinding attempt)"
            ),
        }
    }
}

impl std::error::Error for SsrfRejection {}

/// Why [`validate_url`] rejected a URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlRejection {
    /// The string is not a parseable URL.
    Invalid(url::ParseError),
    /// The URL parsed but its target is not allowed.
    Blocked(SsrfRejection),
}

impl From<SsrfRejection> for UrlRejection {
    fn from(rejection: SsrfRejection) -> Self {
        Self::Blocked(rejection)
    }
}

fn reserved(ip: impl Into<IpAddr>, rule: SsrfRule) -> SsrfRejection {
    SsrfRejection::ReservedIp {
        ip: ip.into(),
        rule,
    }
}

fn blocked_host(host: &str, label: &'static str) -> SsrfRejection {
    SsrfRejection::BlockedHost {
        host: host.to_string(),
        rule: SsrfRule { label, range: None },
    }
}

/// Validates a URL to prevent Server-Side Request Forgery (SSRF) attacks.
///
/// This is the canonical check reused by [`crate::http::validation::validate_url`]
/// (initial request validation and redirect re-validation) and
/// [`crate::util::base_url::is_safe_url`] (`xml:base` resolution), so both call
/// sites enforce the same rule set.
///
/// # Errors
///
/// Returns [`UrlRejection::Invalid`] if the URL is malformed and
/// [`UrlRejection::Blocked`] if it uses an unsupported scheme or resolves to a
/// private/loopback/link-local/metadata host.
pub fn validate_url(url_str: &str) -> Result<Url, UrlRejection> {
    let url = Url::parse(url_str).map_err(UrlRejection::Invalid)?;

    match url.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(SsrfRejection::UnsupportedScheme {
                scheme: scheme.to_string(),
            }
            .into());
        }
    }

    let host = url.host().ok_or(SsrfRejection::MissingHost)?;

    match host {
        url::Host::Ipv4(ip) => validate_ipv4(ip)?,
        url::Host::Ipv6(ip) => validate_ipv6(ip)?,
        url::Host::Domain(domain) => validate_domain(domain)?,
    }

    Ok(url)
}

/// Validates a resolved socket-level IP address.
///
/// Used to re-check DNS resolution results at connect time, closing the DNS
/// rebinding gap where a domain passes [`validate_url`] with a public IP but
/// is later repointed to a private/internal address.
///
/// # Errors
///
/// Returns the matching [`SsrfRejection`] if `ip` is a private, loopback,
/// link-local, or otherwise disallowed address.
///
/// Gated behind the `http` feature: it is only consumed by
/// `http::resolver::SsrfSafeResolver`, and would otherwise be dead code (and
/// fail a `-D warnings` build) with `http` disabled.
#[cfg(feature = "http")]
pub fn validate_ip_addr(ip: IpAddr) -> Result<(), SsrfRejection> {
    match ip {
        IpAddr::V4(ip) => validate_ipv4(ip),
        IpAddr::V6(ip) => validate_ipv6(ip),
    }
}

// The classifier below works on plain integers, one comparison per block, so that it can be
// compared with the Lean model in `formal/` check by check and extracted by Aeneas. The order of
// the checks decides which reason an address gets and is the order of the model.

/// Why an IPv4 address is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V4Block {
    Private,
    Loopback,
    LinkLocal,
    Broadcast,
    Documentation,
    Multicast,
    Reserved,
    IetfProtocol,
    SixToFourRelay,
    Benchmarking,
    SharedAddress,
    As112,
    Amt,
    As112Direct,
    ThisNetwork,
}

/// Why an IPv6 address is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V6Block {
    /// The address carries an IPv4 address (`v4`) that is rejected as `block`.
    Embedded {
        v4: u32,
        block: V4Block,
    },
    Loopback,
    Unspecified,
    LinkLocal,
    SiteLocal,
    UniqueLocal,
    IetfProtocol,
    Documentation,
    DiscardOnly,
    DummyPrefix,
    Nat64Local,
    As112Direct,
    Documentation2,
    SegmentRouting,
    Multicast,
}

/// Whether `ip` is inside `prefix/len`, for `len` in `1..=32`.
const fn v4_in(ip: u32, prefix: u32, len: u32) -> bool {
    (ip ^ prefix) >> (32 - len) == 0
}

/// Whether `ip` is inside `prefix/len`, for `len` in `1..=128`.
const fn v6_in(ip: u128, prefix: u128, len: u32) -> bool {
    (ip ^ prefix) >> (128 - len) == 0
}

/// Classifies an IPv4 address against the IANA special-purpose registry and multicast.
const fn classify_v4(ip: u32) -> Option<V4Block> {
    if v4_in(ip, 0x0A00_0000, 8) {
        return Some(V4Block::Private);
    }
    if v4_in(ip, 0xAC10_0000, 12) {
        return Some(V4Block::Private);
    }
    if v4_in(ip, 0xC0A8_0000, 16) {
        return Some(V4Block::Private);
    }
    if v4_in(ip, 0x7F00_0000, 8) {
        return Some(V4Block::Loopback);
    }
    // Includes the cloud metadata address 169.254.169.254.
    if v4_in(ip, 0xA9FE_0000, 16) {
        return Some(V4Block::LinkLocal);
    }
    if ip == 0xFFFF_FFFF {
        return Some(V4Block::Broadcast);
    }
    // RFC 5737
    if v4_in(ip, 0xC000_0200, 24) {
        return Some(V4Block::Documentation);
    }
    if v4_in(ip, 0xC633_6400, 24) {
        return Some(V4Block::Documentation);
    }
    if v4_in(ip, 0xCB00_7100, 24) {
        return Some(V4Block::Documentation);
    }
    if v4_in(ip, 0xE000_0000, 4) {
        return Some(V4Block::Multicast);
    }
    // RFC 1112; the broadcast address is matched above.
    if v4_in(ip, 0xF000_0000, 4) {
        return Some(V4Block::Reserved);
    }
    // RFC 6890
    if v4_in(ip, 0xC000_0000, 24) {
        return Some(V4Block::IetfProtocol);
    }
    // RFC 3068, deprecated by RFC 7526 but still seen in older configurations.
    if v4_in(ip, 0xC058_6300, 24) {
        return Some(V4Block::SixToFourRelay);
    }
    // RFC 2544
    if v4_in(ip, 0xC612_0000, 15) {
        return Some(V4Block::Benchmarking);
    }
    // Carrier-grade NAT, RFC 6598
    if v4_in(ip, 0x6440_0000, 10) {
        return Some(V4Block::SharedAddress);
    }
    // RFC 7535
    if v4_in(ip, 0xC01F_C400, 24) {
        return Some(V4Block::As112);
    }
    // RFC 7450
    if v4_in(ip, 0xC034_C100, 24) {
        return Some(V4Block::Amt);
    }
    // RFC 7534
    if v4_in(ip, 0xC0AF_3000, 24) {
        return Some(V4Block::As112Direct);
    }
    if v4_in(ip, 0x0000_0000, 8) {
        return Some(V4Block::ThisNetwork);
    }
    None
}

/// The IPv4 address that decides for `ip`, when `ip` is one of the forms that carry one.
///
/// Such an address reaches the IPv4 target on the wire or through a gateway, past every native
/// IPv6 rule. `::` and `::1` have native rules of their own.
#[expect(
    clippy::cast_possible_truncation,
    reason = "each cast keeps the 32 bits that hold the embedded address"
)]
const fn embedded_v4(ip: u128) -> Option<u32> {
    if ip <= 1 {
        return None;
    }
    // Deprecated IPv4-compatible form `::a.b.c.d`.
    if v6_in(ip, 0, 96) {
        return Some(ip as u32);
    }
    // IPv4-mapped form `::ffff:a.b.c.d`.
    if v6_in(ip, 0xFFFF_0000_0000, 96) {
        return Some(ip as u32);
    }
    // IPv4-translated form `::ffff:0:a.b.c.d` (RFC 2765).
    if v6_in(ip, 0xFFFF_0000_0000_0000, 96) {
        return Some(ip as u32);
    }
    // NAT64 well-known prefix (RFC 6052), standard on IPv6-only cloud subnets.
    if v6_in(ip, 0x0064_FF9B << 96, 96) {
        return Some(ip as u32);
    }
    // 6to4 (RFC 3056): the address follows the prefix.
    if v6_in(ip, 0x2002 << 112, 16) {
        return Some((ip >> 80) as u32);
    }
    None
}

/// Classifies an IPv6 address: by its embedded IPv4 address if it has one, else natively.
const fn classify_v6(ip: u128) -> Option<V6Block> {
    if let Some(v4) = embedded_v4(ip) {
        return match classify_v4(v4) {
            Some(block) => Some(V6Block::Embedded { v4, block }),
            None => None,
        };
    }
    if ip == 1 {
        return Some(V6Block::Loopback);
    }
    if ip == 0 {
        return Some(V6Block::Unspecified);
    }
    if v6_in(ip, 0xFE80 << 112, 10) {
        return Some(V6Block::LinkLocal);
    }
    // Deprecated by RFC 3879, still routed inside some sites.
    if v6_in(ip, 0xFEC0 << 112, 10) {
        return Some(V6Block::SiteLocal);
    }
    if v6_in(ip, 0xFC00 << 112, 7) {
        return Some(V6Block::UniqueLocal);
    }
    // The whole IETF Protocol Assignments block (RFC 6890), so that a future registration
    // inside it cannot become reachable silently (#474).
    if v6_in(ip, 0x2001 << 112, 23) {
        return Some(V6Block::IetfProtocol);
    }
    // RFC 3849
    if v6_in(ip, 0x2001_0DB8 << 96, 32) {
        return Some(V6Block::Documentation);
    }
    // RFC 6666
    if v6_in(ip, 0x0100 << 112, 64) {
        return Some(V6Block::DiscardOnly);
    }
    // RFC 9780
    if v6_in(ip, 0x0100_0000_0000_0001 << 64, 64) {
        return Some(V6Block::DummyPrefix);
    }
    // RFC 8215
    if v6_in(ip, 0x0064_FF9B_0001 << 80, 48) {
        return Some(V6Block::Nat64Local);
    }
    // RFC 7534
    if v6_in(ip, 0x2620_004F_8000 << 80, 48) {
        return Some(V6Block::As112Direct);
    }
    // RFC 9637
    if v6_in(ip, 0x3FFF << 112, 20) {
        return Some(V6Block::Documentation2);
    }
    // RFC 9602
    if v6_in(ip, 0x5F00 << 112, 16) {
        return Some(V6Block::SegmentRouting);
    }
    if v6_in(ip, 0xFF00 << 112, 8) {
        return Some(V6Block::Multicast);
    }
    None
}

impl V4Block {
    const fn rule(self) -> SsrfRule {
        let (label, range) = match self {
            Self::Private => ("Private IP address", Some("RFC 1918")),
            Self::Loopback => ("Loopback address", None),
            Self::LinkLocal => ("Link-local address", Some("169.254.0.0/16")),
            Self::Broadcast => ("Broadcast address", None),
            Self::Documentation => ("Documentation IP", Some("RFC 5737")),
            Self::Multicast => ("Multicast address", Some("224.0.0.0/4")),
            Self::Reserved => ("Reserved address", Some("240.0.0.0/4")),
            Self::IetfProtocol => ("IETF protocol assignment address", Some("192.0.0.0/24")),
            Self::SixToFourRelay => ("6to4 relay anycast address", Some("192.88.99.0/24")),
            Self::Benchmarking => ("Benchmarking address", Some("198.18.0.0/15")),
            Self::SharedAddress => ("Carrier-grade NAT address", Some("100.64.0.0/10")),
            Self::As112 => ("AS112-v4 address", Some("192.31.196.0/24")),
            Self::Amt => ("AMT address", Some("192.52.193.0/24")),
            Self::As112Direct => (
                "Direct Delegation AS112 Service address",
                Some("192.175.48.0/24"),
            ),
            Self::ThisNetwork => ("0.0.0.0/8 range", None),
        };
        SsrfRule { label, range }
    }
}

impl V6Block {
    /// The rejection of `ip`; an embedded IPv4 address is reported in place of `ip`.
    fn rejection(self, ip: Ipv6Addr) -> SsrfRejection {
        let (label, range) = match self {
            Self::Embedded { v4, block } => {
                return reserved(Ipv4Addr::from_bits(v4), block.rule());
            }
            Self::Loopback => ("IPv6 loopback address", None),
            Self::Unspecified => ("IPv6 unspecified address", None),
            Self::LinkLocal => ("IPv6 link-local address", Some("fe80::/10")),
            Self::SiteLocal => ("IPv6 site-local address", Some("fec0::/10")),
            Self::UniqueLocal => ("IPv6 unique local address", Some("fc00::/7")),
            Self::IetfProtocol => (
                "IPv6 IETF Protocol Assignments address",
                Some("2001::/23, RFC 6890"),
            ),
            Self::Documentation => ("IPv6 documentation address", Some("2001:db8::/32")),
            Self::DiscardOnly => ("IPv6 discard-only address", Some("100::/64")),
            Self::DummyPrefix => ("IPv6 dummy prefix address", Some("100:0:0:1::/64")),
            Self::Nat64Local => ("IPv6 NAT64 local-use address", Some("64:ff9b:1::/48")),
            Self::As112Direct => (
                "IPv6 Direct Delegation AS112 Service address",
                Some("2620:4f:8000::/48"),
            ),
            Self::Documentation2 => ("IPv6 documentation address", Some("3fff::/20")),
            Self::SegmentRouting => ("IPv6 segment routing address", Some("5f00::/16")),
            Self::Multicast => ("IPv6 multicast address", Some("ff00::/8")),
        };
        reserved(ip, SsrfRule { label, range })
    }
}

/// Validates an IPv4 address to prevent SSRF.
fn validate_ipv4(ip: Ipv4Addr) -> Result<(), SsrfRejection> {
    classify_v4(ip.to_bits()).map_or(Ok(()), |block| Err(reserved(ip, block.rule())))
}

/// Validates an IPv6 address to prevent SSRF.
fn validate_ipv6(ip: Ipv6Addr) -> Result<(), SsrfRejection> {
    classify_v6(ip.to_bits()).map_or(Ok(()), |block| Err(block.rejection(ip)))
}

/// Validates a domain name to prevent SSRF.
fn validate_domain(domain: &str) -> Result<(), SsrfRejection> {
    let domain_lower = domain.to_lowercase();
    // One or more trailing root-label dots (RFC 1035 §3.1, e.g. `localhost.`,
    // `localhost..`) resolve identically to the un-dotted form via every
    // standard stub resolver, so they must be stripped before the blocklist
    // checks below or they silently break the exact-match and `ends_with`
    // comparisons.
    let normalized = domain_lower.trim_end_matches('.');

    if LOCALHOST_VARIANTS.contains(&normalized) {
        return Err(blocked_host(domain, "Localhost domain"));
    }

    for tld in INTERNAL_TLDS {
        if normalized.ends_with(tld) {
            return Err(blocked_host(domain, "Internal domain TLD"));
        }
    }

    if METADATA_DOMAINS.contains(&normalized) {
        return Err(blocked_host(domain, "Cloud metadata domain"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_oracle::Oracle;
    use serde_json::json;
    use std::net::Ipv4Addr;
    use std::num::NonZero;

    /// Every variant, to read the oracle's variant names.
    const V4_BLOCKS: [V4Block; 15] = [
        V4Block::Private,
        V4Block::Loopback,
        V4Block::LinkLocal,
        V4Block::Broadcast,
        V4Block::Documentation,
        V4Block::Multicast,
        V4Block::Reserved,
        V4Block::IetfProtocol,
        V4Block::SixToFourRelay,
        V4Block::Benchmarking,
        V4Block::SharedAddress,
        V4Block::As112,
        V4Block::Amt,
        V4Block::As112Direct,
        V4Block::ThisNetwork,
    ];

    /// Compares all 2^24 addresses of `octet.0.0.0/8` with the oracle's runs.
    fn compare_v4_octet(oracle: &mut Oracle, octet: u32) {
        let runs = oracle.call("v4_runs", &json!({ "octet": octet }));
        let mut next = u64::from(octet) << 24;
        for run in runs.as_array().expect("runs") {
            let length = run[0].as_u64().expect("run length");
            let expected = run[1].as_str().map(|name| {
                *V4_BLOCKS
                    .iter()
                    .find(|block| format!("{block:?}") == name)
                    .unwrap_or_else(|| panic!("unknown block {name}"))
            });
            for ip in next..next + length {
                let ip = u32::try_from(ip).expect("an IPv4 address");
                assert_eq!(classify_v4(ip), expected, "{}", Ipv4Addr::from_bits(ip));
            }
            next += length;
        }
        assert_eq!(
            next,
            u64::from(octet + 1) << 24,
            "runs of {octet} are short"
        );
    }

    #[test]
    #[ignore = "all of IPv4 against the Lean oracle; run by formal.yml with --release"]
    fn classify_v4_agrees_with_the_model_on_every_address() {
        let workers = std::thread::available_parallelism().map_or(1, NonZero::get);
        std::thread::scope(|scope| {
            for first in (0..256).take(workers) {
                scope.spawn(move || {
                    let mut oracle = Oracle::spawn();
                    for octet in (first..256).step_by(workers) {
                        compare_v4_octet(&mut oracle, octet);
                    }
                });
            }
        });
    }

    #[test]
    fn test_validate_url_public_ok() {
        assert!(validate_url("https://example.com/feed.xml").is_ok());
    }

    #[test]
    fn test_validate_url_rejects_private_ip() {
        assert!(validate_url("http://10.0.0.1/").is_err());
    }

    #[test]
    #[cfg(feature = "http")]
    fn test_validate_ip_addr_rejects_loopback() {
        assert!(validate_ip_addr(IpAddr::V4(Ipv4Addr::LOCALHOST)).is_err());
    }

    #[test]
    #[cfg(feature = "http")]
    fn test_validate_ip_addr_rejects_metadata() {
        assert!(validate_ip_addr(IpAddr::V4(Ipv4Addr::from_octets([169, 254, 169, 254]))).is_err());
    }

    #[test]
    #[cfg(feature = "http")]
    fn test_validate_ip_addr_accepts_public() {
        assert!(validate_ip_addr(IpAddr::V4(Ipv4Addr::from_octets([8, 8, 8, 8]))).is_ok());
    }

    #[test]
    #[cfg(feature = "http")]
    fn test_validate_ip_addr_rejects_ipv6_unspecified() {
        assert!(validate_ip_addr(IpAddr::V6(Ipv6Addr::UNSPECIFIED)).is_err());
    }

    #[test]
    fn test_validate_url_rejects_ipv4_mapped_loopback() {
        // ::ffff:127.0.0.1 is not caught by is_loopback()/is_unicast_link_local()
        // on Ipv6Addr; it must be unwrapped via to_ipv4_mapped() and re-checked.
        assert!(validate_url("http://[::ffff:127.0.0.1]/").is_err());
    }

    #[test]
    fn test_validate_url_rejects_ipv4_mapped_private() {
        assert!(validate_url("http://[::ffff:10.0.0.1]/").is_err());
    }

    #[test]
    fn test_validate_url_allows_ipv4_mapped_public() {
        assert!(validate_url("http://[::ffff:8.8.8.8]/").is_ok());
    }

    #[test]
    fn test_validate_url_rejects_ipv4_compatible_loopback() {
        // ::127.0.0.1 (deprecated IPv4-compatible form) is distinct from the
        // literal ::1 that is_loopback() recognizes.
        assert!(validate_url("http://[::127.0.0.1]/").is_err());
    }

    #[test]
    fn test_validate_url_rejects_ipv4_compatible_metadata() {
        assert!(validate_url("http://[::169.254.169.254]/").is_err());
    }

    #[test]
    fn test_validate_url_allows_ipv4_compatible_public() {
        assert!(validate_url("http://[::8.8.8.8]/").is_ok());
    }

    #[test]
    fn test_validate_url_rejects_nat64_metadata() {
        // 64:ff9b::a9fe:a9fe is the RFC 6052 NAT64 encoding of 169.254.169.254.
        assert!(validate_url("http://[64:ff9b::a9fe:a9fe]/").is_err());
    }

    #[test]
    fn test_validate_url_rejects_nat64_private() {
        // 64:ff9b::a00:1 encodes 10.0.0.1.
        assert!(validate_url("http://[64:ff9b::a00:1]/").is_err());
    }

    #[test]
    fn test_validate_url_allows_nat64_public() {
        // 64:ff9b::808:808 encodes 8.8.8.8.
        assert!(validate_url("http://[64:ff9b::808:808]/").is_ok());
    }

    // --- #452: trailing-dot FQDN normalization ---

    #[test]
    fn test_validate_domain_rejects_trailing_dot_metadata_google() {
        assert!(validate_domain("metadata.google.internal.").is_err());
    }

    #[test]
    fn test_validate_domain_rejects_trailing_dot_localhost() {
        assert!(validate_domain("localhost.").is_err());
    }

    #[test]
    fn test_validate_domain_rejects_trailing_dot_metadata() {
        assert!(validate_domain("metadata.").is_err());
    }

    #[test]
    fn test_validate_domain_rejects_trailing_dot_internal_tld() {
        assert!(validate_domain("server.local.").is_err());
        assert!(validate_domain("server.internal.").is_err());
    }

    #[test]
    fn test_validate_domain_allows_trailing_dot_public() {
        assert!(validate_domain("example.com.").is_ok());
    }

    #[test]
    fn test_validate_domain_rejects_multiple_trailing_dots() {
        assert!(validate_domain("localhost..").is_err());
        assert!(validate_domain("metadata.google.internal..").is_err());
        assert!(validate_domain("server.internal..").is_err());
    }

    #[test]
    fn test_validate_url_rejects_trailing_dot_metadata_google() {
        assert!(validate_url("http://metadata.google.internal./").is_err());
    }

    // --- #453: additional IANA special-purpose IPv4 ranges ---

    #[test]
    fn test_validate_ipv4_rejects_multicast_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([224, 0, 0, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([239, 255, 255, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([223, 255, 255, 255])).is_ok());
    }

    #[test]
    fn test_validate_ipv4_rejects_reserved_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([240, 0, 0, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([255, 255, 255, 254])).is_err());
    }

    #[test]
    fn test_validate_ipv4_rejects_ietf_protocol_assignment_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 0, 0, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 0, 0, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([191, 255, 255, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 0, 1, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv4_rejects_6to4_relay_anycast_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 88, 99, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 88, 99, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 88, 98, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 88, 100, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv4_rejects_benchmarking_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([198, 18, 0, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([198, 19, 255, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([198, 17, 255, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([198, 20, 0, 0])).is_ok());
    }

    // --- #453/#474: IANA special-purpose IPv6 ranges ---

    #[test]
    fn test_validate_ipv6_rejects_ietf_protocol_assignments_2001_23_boundaries() {
        // #474: the whole 2001::/23 block is blocked in one check, so every
        // sub-range previously enumerated individually (Teredo, ORCHIDv2,
        // deprecated ORCHID, DRIP, PCP/TURN/DNS-SD anycast, benchmarking,
        // AMT, AS112-v6) is covered here instead of by dedicated tests.
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 0, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2001, 0x01ff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2000, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_ok()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0200, 0, 0, 0, 0, 0, 0])).is_ok());
        // 2001:1:: itself (no anycast suffix) is unassigned within 2001::/23
        // and must now be blocked, not just 2001:1::1/2/3 (see #474).
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 1, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 1, 0, 0, 0, 0, 0, 1])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 1, 0, 0, 0, 0, 0, 2])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 1, 0, 0, 0, 0, 0, 3])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 2, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 3, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x2001, 4, 0x0112, 0, 0, 0, 0, 0])).is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0010, 0, 0, 0, 0, 0, 0])).is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0020, 0, 0, 0, 0, 0, 0])).is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0030, 0, 0, 0, 0, 0, 0])).is_err()
        );
    }

    #[test]
    fn test_validate_ipv6_rejects_documentation_boundaries() {
        // 2001:db8::/32 is a separate top-level IANA allocation, not a
        // sub-range of 2001::/23 above (segments[1] = 0x0db8 falls outside
        // the block's 0x0000-0x01ff mask).
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0db8, 0, 0, 0, 0, 0, 0])).is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2001, 0x0db8, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2001, 0x0db7, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_ok()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x2001, 0x0db9, 0, 0, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_rejects_discard_only_boundaries() {
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0100, 0, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x0100, 0, 0, 0, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x00ff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_ok()
        );
        // 0x0100:0:0:1::/64 is the RFC 9780 Dummy IPv6 Prefix (see #471),
        // contiguous with the discard-only prefix above; blocked too.
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0100, 0, 0, 1, 0, 0, 0, 0])).is_err());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0100, 0, 0, 2, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_rejects_nat64_local_use_boundaries() {
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([0x0064, 0xff9b, 1, 0, 0, 0, 0, 0])).is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x0064, 0xff9b, 1, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x0064, 0xff9b, 0, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_ok()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0064, 0xff9b, 2, 0, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_judges_6to4_by_the_embedded_ipv4() {
        // 2002::/16 (RFC 3056) carries the IPv4 address after the prefix (#748).
        let six_to_four = |high, low| Ipv6Addr::from_segments([0x2002, high, low, 0, 0, 0, 0, 1]);
        for (high, low) in [(0x7f00, 0x0001), (0x0a00, 0x0001), (0xa9fe, 0xa9fe), (0, 0)] {
            assert!(validate_ipv6(six_to_four(high, low)).is_err());
        }
        assert!(validate_ipv6(six_to_four(0x0808, 0x0808)).is_ok());
    }

    // --- #462: IANA AS112/AMT/PCP anycast sub-ranges ---

    #[test]
    fn test_validate_ipv4_rejects_as112_v4_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 31, 196, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 31, 196, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 31, 195, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 31, 197, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv4_rejects_amt_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 52, 193, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 52, 193, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 52, 192, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 52, 194, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv4_rejects_direct_delegation_as112_boundaries() {
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 175, 48, 0])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 175, 48, 255])).is_err());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 175, 47, 255])).is_ok());
        assert!(validate_ipv4(Ipv4Addr::from_octets([192, 175, 49, 0])).is_ok());
    }

    // --- #471: stale assertions + remaining IANA IPv6 special-purpose gaps ---

    #[test]
    fn test_validate_ipv6_rejects_dummy_prefix_boundaries() {
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0100, 0, 0, 1, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x0100, 0, 0, 1, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x0100, 0, 0, 2, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_rejects_documentation_3fff_boundaries() {
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x3fff, 0, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x3fff, 0x0fff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x3fff, 0x1000, 0, 0, 0, 0, 0, 0])).is_ok());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x3ffe, 0xffff, 0, 0, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_rejects_segment_routing_5f00_boundaries() {
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x5f00, 0, 0, 0, 0, 0, 0, 0])).is_err());
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x5f00, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x5eff, 0xffff, 0, 0, 0, 0, 0, 0])).is_ok());
        assert!(validate_ipv6(Ipv6Addr::from_segments([0x5f01, 0, 0, 0, 0, 0, 0, 0])).is_ok());
    }

    #[test]
    fn test_validate_ipv6_rejects_direct_delegation_as112_boundaries() {
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2620, 0x004f, 0x8000, 0, 0, 0, 0, 0
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2620, 0x004f, 0x8000, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff
            ]))
            .is_err()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2620, 0x004f, 0x7fff, 0, 0, 0, 0, 0
            ]))
            .is_ok()
        );
        assert!(
            validate_ipv6(Ipv6Addr::from_segments([
                0x2620, 0x004f, 0x8001, 0, 0, 0, 0, 0
            ]))
            .is_ok()
        );
    }
}
