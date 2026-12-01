---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: values-limits-ci (json-feed)

> [!info]
> Merged into the spec. Change set: #617, #618, #619, #620, #625, #626.

## MODIFIED

- FR-007: object members add node weight (20 for the first, 4 for each later one); new per-document budget `max_json_extension_memory_bytes` (32 MiB default, 4 MiB strict, 256 MiB permissive) admitting values in document order with refunds for replaced duplicates, count-cap evictions and replaced `items` (#617).
- FR-012: truncation counts bytes and cuts at a character boundary (#618).
- NFR-PERF-001, edge cases, plan risks and Known Discrepancies updated; T010 and T012 ticked.

## Deviations

- Adding `max_json_extension_memory_bytes` is a breaking change for exhaustive `ParserLimits` struct literals.
- The memory estimate is about 1.4 times too low for very short strings.
