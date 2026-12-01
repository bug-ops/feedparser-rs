//! Benchmarks for each `parse_date` stage.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use feedparser_rs::util::date::parse_date;
use std::hint::black_box;

/// One input per `parse_date` stage, ordered by how late the stage runs.
const INPUTS: &[(&str, &str)] = &[
    ("rfc3339", "2024-12-14T10:30:45Z"),
    ("rfc2822", "Sat, 14 Dec 2024 10:30:45 +0000"),
    ("rfc2822_wrong_weekday", "Mon, 14 Dec 2024 10:30:45 +0000"),
    ("asctime", "Sat Dec 14 10:30:45 2024"),
    ("first_format", "2024-1-4T10:30:45+02:00"),
    ("last_format", "14-December-2024"),
    ("invalid", "not a date"),
];

fn bench_parse_date(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse_date");

    for &(name, input) in INPUTS {
        group.bench_with_input(BenchmarkId::from_parameter(name), input, |b, input| {
            b.iter(|| parse_date(black_box(input)));
        });
    }

    group.finish();
}

criterion_group!(benches, bench_parse_date);
criterion_main!(benches);
