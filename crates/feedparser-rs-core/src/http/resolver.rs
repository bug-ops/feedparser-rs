//! Custom DNS resolver enforcing SSRF protection on resolved addresses.
//!
//! [`validate_url`](super::validation::validate_url) only inspects the literal
//! host in a URL string. That check alone does not stop DNS rebinding: a
//! domain that resolves to a public IP when the request is validated can be
//! repointed to a private, loopback, or metadata address by the time the
//! connection is actually established. This resolver re-validates every
//! resolved socket address and drops any that are unsafe, closing that gap
//! at connect time rather than at URL-parse time.

use super::FetchError;
use crate::util::ssrf::{SsrfRejection, validate_ip_addr};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::net::{SocketAddr, ToSocketAddrs};

/// [`Resolve`] implementation that filters DNS results down to publicly
/// routable addresses, rejecting private, loopback, link-local, and cloud
/// metadata IPs even when the requested domain itself passed literal-host
/// validation.
#[derive(Debug, Default)]
pub(super) struct SsrfSafeResolver;

/// Keeps only socket addresses that pass SSRF validation.
///
/// Extracted from [`SsrfSafeResolver::resolve`] so the filtering rule can be
/// unit-tested against a fixed address list without performing real DNS
/// resolution.
fn filter_safe_addrs(addrs: impl Iterator<Item = SocketAddr>) -> Vec<SocketAddr> {
    addrs
        .filter(|addr| validate_ip_addr(addr.ip()).is_ok())
        .collect()
}

impl Resolve for SsrfSafeResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();

        Box::pin(async move {
            let lookup_host = host.clone();
            let addrs =
                tokio::task::spawn_blocking(move || (lookup_host.as_str(), 0u16).to_socket_addrs())
                    .await
                    .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?
                    .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;

            let safe_addrs = filter_safe_addrs(addrs);

            if safe_addrs.is_empty() {
                return Err(Box::new(FetchError::BlockedAddress {
                    reason: SsrfRejection::NoPublicAddress { host },
                })
                    as Box<dyn std::error::Error + Send + Sync>);
            }

            Ok(Box::new(safe_addrs.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_oracle::Oracle;
    use proptest::prelude::*;
    use proptest::test_runner::{Config, TestRunner};
    use serde_json::{Value, json};
    use std::cell::RefCell;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use std::str::FromStr;

    /// Drives a resolver future to completion without pulling in a full
    /// async test harness (`localhost` resolves via the hosts file/loopback
    /// stack, so this stays offline and deterministic).
    fn block_on_resolve(name: &str) -> Result<Addrs, Box<dyn std::error::Error + Send + Sync>> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("failed to build test runtime");
        rt.block_on(SsrfSafeResolver.resolve(Name::from_str(name).expect("valid DNS name")))
    }

    #[test]
    fn test_resolver_rejects_loopback_only_name() {
        // "localhost" resolves to 127.0.0.1/::1 without a network query.
        let result = block_on_resolve("localhost");
        assert!(result.is_err());
    }

    fn encode(ip: IpAddr) -> Value {
        match ip {
            IpAddr::V4(ip) => json!({ "v4": ip.to_bits() }),
            IpAddr::V6(ip) => json!({ "v6": format!("{:032x}", ip.to_bits()) }),
        }
    }

    /// Addresses of both outcomes: any address is mostly public, so blocked ones are added.
    fn any_address() -> impl Strategy<Value = IpAddr> {
        let blocked = prop::sample::select(vec![
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "8.8.8.8",
            "::1",
            "64:ff9b::7f00:1",
            "2002:a00:1::",
            "ff02::1",
            "2606:4700:4700::1111",
        ]);
        prop_oneof![
            any::<u32>().prop_map(|ip| Ipv4Addr::from_bits(ip).into()),
            any::<u128>().prop_map(|ip| Ipv6Addr::from_bits(ip).into()),
            blocked.prop_map(|ip| ip.parse().expect("an address")),
        ]
    }

    /// FR-020: the filter keeps what the model's resolver keeps, in the same order.
    #[test]
    #[ignore = "needs the Lean oracle; the formal-diff CI job runs it with --ignored"]
    fn filter_safe_addrs_agrees_with_the_model() {
        let oracle = RefCell::new(Oracle::spawn());
        let mut runner = TestRunner::new(Config::default());
        let result = runner.run(&prop::collection::vec(any_address(), 0..8), |addrs| {
            let input: Vec<Value> = addrs.iter().copied().map(encode).collect();
            let expected = oracle
                .borrow_mut()
                .call("resolve", &json!({ "addrs": input }));
            let kept: Vec<Value> =
                filter_safe_addrs(addrs.iter().map(|&ip| SocketAddr::new(ip, 0)))
                    .iter()
                    .map(|addr| encode(addr.ip()))
                    .collect();
            // `null` is the model's `NoPublicAddress`, which the resolver raises for no address.
            let actual = if kept.is_empty() {
                Value::Null
            } else {
                Value::Array(kept)
            };
            prop_assert_eq!(actual, expected);
            Ok(())
        });
        if let Err(failure) = result {
            panic!("Rust and the Lean model disagree: {failure}");
        }
    }

    #[test]
    fn test_filter_safe_addrs_drops_metadata_and_loopback() {
        let addrs = [
            "8.8.8.8:0".parse().unwrap(),
            "169.254.169.254:0".parse().unwrap(),
            "127.0.0.1:0".parse().unwrap(),
        ];

        let filtered = filter_safe_addrs(addrs.into_iter());

        assert_eq!(filtered, vec!["8.8.8.8:0".parse().unwrap()]);
    }

    #[test]
    fn test_filter_safe_addrs_empty_when_all_unsafe() {
        let addrs = [
            "169.254.169.254:0".parse().unwrap(),
            "10.0.0.5:0".parse().unwrap(),
        ];

        assert!(filter_safe_addrs(addrs.into_iter()).is_empty());
    }
}
