#![no_main]

use feedparser_rs::util::sanitize::sanitize_html;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &str| {
    let _ = sanitize_html(input);
});
