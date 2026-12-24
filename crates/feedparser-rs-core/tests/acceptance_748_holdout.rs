//! Holdout for #748: 6to4 is unwrapped, so only the embedded IPv4 decides.

use feedparser_rs::http::validate_url;
use proptest::prelude::*;

proptest! {
    #[test]
    fn test_validate_url_6to4_blocked_iff_embedded_ipv4_is(
        v4 in prop_oneof![
            any::<u32>(),
            (0x7f00_0000_u32..=0x7fff_ffff),
            (0x0a00_0000_u32..=0x0aff_ffff),
        ],
        rest in any::<u128>(),
    ) {
        let embedded = std::net::Ipv4Addr::from(v4);
        let six = std::net::Ipv6Addr::from(
            (0x2002_u128 << 112) | (u128::from(v4) << 80) | (rest & ((1 << 80) - 1)),
        );
        prop_assert_eq!(
            validate_url(&format!("http://[{six}]/")).is_err(),
            validate_url(&format!("http://{embedded}/")).is_err(),
            "{} embeds {}", six, embedded
        );
    }
}
