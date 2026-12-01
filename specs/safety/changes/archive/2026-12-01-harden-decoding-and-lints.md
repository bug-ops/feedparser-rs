---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: harden-decoding-and-lints (safety)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

**NFR-REL-001**

> ### NFR-REL-001
>
> `cargo-fuzz` targets in `fuzz/` (outside the workspace, pinned nightly) cover `parse_bytes`,
> `parse_with_limits` (strict), `detect_format`, `date_parsing`, `sanitize` and `encoding`
> (decoding with an HTTP hint). `.github/workflows/fuzz.yml` runs each for 60 seconds on pull
> requests matching its path filter and for 900 seconds weekly. It is not a required check.

## MODIFIED

### Success Criteria

Old:

> `test_sanitize_wiring.rs`, `test_parser_limits.rs`, `test_url_security.rs`,
> `test_adversarial_input.rs` pass.

New:

> `test_sanitize_wiring.rs`, `test_parser_limits.rs`, `test_url_security.rs`,
> `test_adversarial_input.rs` pass; the fuzz targets run without crashes.

### Known Discrepancies

Old:

> - No fuzzing (#529).

New:

> - Input is decoded before the `max_feed_size_bytes` check (#577).
> - `fuzz/Cargo.lock` is not covered by Dependabot or `cargo deny` (#578).
> - No property-based tests (#576).
> - One scoped `unsafe` block remains in `NamespacePrefix::prefix` (#571).

## REMOVED

None.

## Deviations

None.
