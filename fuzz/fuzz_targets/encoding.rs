#![no_main]

use libfuzzer_sys::fuzz_target;

// Input layout: "<Content-Type header>\n<body>"
fuzz_target!(|data: &[u8]| {
    let (content_type, body) = match data.iter().position(|&byte| byte == b'\n') {
        Some(end) => (std::str::from_utf8(&data[..end]).ok(), &data[end + 1..]),
        None => (None, data),
    };
    let _ = feedparser_rs::fuzz_parse_with_content_type(body, content_type);
});
