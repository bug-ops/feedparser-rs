//! Heap bound for JSON Feed extension members dropped by the size, node and count caps (#606).

use feedparser_rs::{ParserLimits, Result, parse_with_limits};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const CAP: usize = 1024 * 1024;
const MIB: usize = 1024 * 1024;

fn zeros(elements: usize) -> String {
    format!("[{}0]", "0,".repeat(elements))
}

fn document(members: &str) -> String {
    format!(r#"{{"version":"https://jsonfeed.org/version/1.1",{members},"items":[]}}"#)
}

// One test: dhat allows a single profiler per process.
#[test]
fn test_dropped_extensions_are_not_materialized() -> Result<()> {
    let oversized = document(&format!(r#""_x":{}"#, zeros(2_000_000)));
    let many: Vec<String> = (0..300)
        .map(|i| format!(r#""_x{i:03}":{}"#, zeros(10_000)))
        .collect();
    let limits = ParserLimits {
        max_text_length: CAP,
        max_json_extensions: 2,
        ..ParserLimits::default()
    };

    // Within the default size cap, but far past its node cap.
    let dense = document(&format!(r#""_x":{}"#, zeros(5_000_000)));

    for (data, limits, kept, peak_limit) in [
        (oversized, limits, 0, 8 * MIB),
        (document(&many.join(",")), limits, 2, 8 * MIB),
        (dense, ParserLimits::default(), 0, 32 * MIB),
    ] {
        let profiler = dhat::Profiler::builder()
            .testing()
            .trim_backtraces(Some(4))
            .build();
        let feed = parse_with_limits(data.as_bytes(), limits)?;
        let peak = dhat::HeapStats::get().max_bytes;
        drop(profiler);

        assert_eq!(feed.feed.json_extensions.len(), kept);
        assert!(peak < peak_limit, "peak {peak} B for {} B", data.len());
    }
    Ok(())
}
