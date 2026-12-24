//! Utility functions for feed parsing
//!
//! This module provides helper functions for common feed parsing tasks.

pub mod base_url;
pub mod date;
pub mod encoding;
mod foreign_content;
mod foreign_names;
mod html_cost;
mod html_tags;
mod inner_base;
pub mod sanitize;
/// Shared SSRF validation logic, reused by `http::validation` and `base_url`
pub(crate) mod ssrf;
mod tag_bounds;
/// Text processing utilities
pub mod text;
/// URL scheme allow-list applied to every URL-valued output field
pub(crate) mod url_scheme;

// Re-export commonly used functions
pub use base_url::{BaseUrlContext, combine_bases, is_safe_url, resolve_url};
pub use date::parse_date;
