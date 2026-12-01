#![no_main]

use feedparser_rs::util::date::parse_date;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &str| {
    let _ = parse_date(input);
});
