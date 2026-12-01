//! `ParseOptions.limits`: the core parser limits exposed to JavaScript.

use feedparser_rs::ParserLimits as CoreParserLimits;
use napi::{Error, Result, Status};
use napi_derive::napi;

/// Largest integer a JavaScript number represents exactly (`2^53 - 1`).
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Converts a snake case field name to the camel case name JavaScript sees.
fn camel_case(field: &str) -> String {
    let mut out = String::with_capacity(field.len());
    for (index, part) in field.split('_').enumerate() {
        let mut chars = part.chars();
        match chars.next() {
            Some(first) if index > 0 => {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
            Some(first) => {
                out.push(first);
                out.push_str(chars.as_str());
            }
            None => {}
        }
    }
    out
}

/// Validates a JavaScript number as a `usize` limit.
///
/// Rejects negative, fractional, non-finite and unsafe-integer values, and values
/// that do not fit this platform's `usize`, naming the offending field.
#[expect(clippy::float_cmp, reason = "an exact comparison is the integer test")]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "`value` is checked to be an integer within 0..=2^53-1 first"
)]
fn limit_value(field: &str, value: f64) -> Result<usize> {
    let valid =
        value.is_finite() && (0.0..=MAX_SAFE_INTEGER).contains(&value) && value.trunc() == value;
    valid
        .then(|| usize::try_from(value as u64).ok())
        .flatten()
        .ok_or_else(|| {
            Error::new(
                Status::InvalidArg,
                format!(
                    "limits.{}: expected an integer between 0 and 2^53-1 that fits this platform, got {value}",
                    camel_case(field)
                ),
            )
        })
}

macro_rules! define_node_limits {
    ($($(#[doc = $doc:tt])* $field:ident, $setter:ident = $default:expr;)+) => {
        /// Parser resource limits (`DoS` protection)
        ///
        /// Every field is optional; an omitted one keeps the core default. Values must be
        /// integers between 0 and 2^53-1; anything else throws an error with code
        /// `InvalidArg` naming the field.
        #[napi(object)]
        #[derive(Default)]
        pub struct ParserLimits {
            $(
                $(#[doc = $doc])*
                pub $field: Option<f64>,
            )+
        }

        impl ParserLimits {
            /// Converts to core limits, validating every set field.
            pub(crate) fn into_core(self) -> Result<CoreParserLimits> {
                let mut limits = CoreParserLimits::default();
                $(
                    if let Some(value) = self.$field {
                        limits.$field = limit_value(stringify!($field), value)?;
                    }
                )+
                Ok(limits)
            }
        }
    };
}

feedparser_rs::__parser_limit_fields!(define_node_limits);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_matches_napi_field_names() {
        assert_eq!(camel_case("max_entries"), "maxEntries");
        assert_eq!(
            camel_case("max_json_extension_memory_bytes"),
            "maxJsonExtensionMemoryBytes"
        );
    }

    #[test]
    fn accepts_integers_in_range() {
        assert_eq!(limit_value("max_entries", 0.0).ok(), Some(0));
        assert_eq!(limit_value("max_entries", 42.0).ok(), Some(42));
        assert_eq!(
            limit_value("max_entries", MAX_SAFE_INTEGER).ok(),
            usize::try_from(9_007_199_254_740_991_u64).ok()
        );
    }

    #[test]
    fn rejects_invalid_values_naming_the_field() {
        for value in [-1.0, 1.5, f64::NAN, f64::INFINITY, 2f64.powi(53)] {
            let err = limit_value("max_entries", value).expect_err("must be rejected");
            assert_eq!(err.status, Status::InvalidArg, "{value}");
            assert!(err.reason.contains("limits.maxEntries"), "{}", err.reason);
        }
    }

    #[test]
    fn unset_fields_keep_core_defaults() {
        let limits = ParserLimits {
            max_entries: Some(5.0),
            ..ParserLimits::default()
        }
        .into_core()
        .expect("valid");
        assert_eq!(limits.max_entries, 5);
        assert_eq!(limits.max_tags, CoreParserLimits::default().max_tags);
    }
}
