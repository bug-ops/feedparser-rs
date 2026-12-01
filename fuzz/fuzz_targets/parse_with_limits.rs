#![no_main]

use feedparser_rs::{ParserLimits, parse_with_limits};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = parse_with_limits(data, ParserLimits::strict());
});
