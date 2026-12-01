//! Heap bound for JSON Feed extension members: the size, node and count caps (#606) and
//! the per-document memory budget (#617).

use feedparser_rs::{ParserLimits, Result, parse_with_limits};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const CAP: usize = 1024 * 1024;
const MIB: usize = 1024 * 1024;

fn zeros(elements: usize) -> String {
    format!("[{}0]", "0,".repeat(elements))
}

fn document(members: &str) -> String {
    format!(r#"{{"version":"https://jsonfeed.org/version/1.1",{members}}}"#)
}

fn items(count: usize, extension: &str) -> String {
    let item = format!(r#"{{"_x":{extension}}}"#);
    document(&format!(r#""items":[{}]"#, vec![item; count].join(",")))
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

    // Each value is within the per-value caps, so only the document budget applies.
    let arrays = items(15, &zeros(327_000));
    let keys: Vec<_> = (0..327_000).map(|i| format!(r#""k{i}":0"#)).collect();
    let object = document(&format!(r#""_x":{{{}}}"#, keys.join(",")));
    // Every one-member object allocates a whole B-tree leaf.
    let tiny_objects = items(50, &format!("[{}]", vec![r#"{"a":0}"#; 1000].join(",")));
    let small_budget = ParserLimits {
        max_json_extension_memory_bytes: 4 * MIB,
        ..ParserLimits::default()
    };

    for (data, limits, kept, peak_limit) in [
        (oversized, limits, 0, 8 * MIB),
        (document(&many.join(",")), limits, 2, 8 * MIB),
        (dense, ParserLimits::default(), 0, 32 * MIB),
        (arrays, ParserLimits::default(), 3, 64 * MIB),
        (object, ParserLimits::default(), 0, 32 * MIB),
        (tiny_objects, small_budget, 5, 8 * MIB),
    ] {
        let profiler = dhat::Profiler::builder()
            .testing()
            .trim_backtraces(Some(4))
            .build();
        let feed = parse_with_limits(data.as_bytes(), limits)?;
        let peak = dhat::HeapStats::get().max_bytes;
        drop(profiler);

        let in_entries: usize = feed
            .entries
            .iter()
            .map(|entry| entry.json_extensions.len())
            .sum();
        assert_eq!(feed.feed.json_extensions.len() + in_entries, kept);
        assert!(peak < peak_limit, "peak {peak} B for {} B", data.len());
    }
    Ok(())
}
