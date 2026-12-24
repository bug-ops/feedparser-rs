---
aliases:
  - Safety Tasks
tags:
  - sdd
  - tasks
  - security
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
  - "[[safety/plan]]"
---

# Tasks: Sanitization, Limits, URL Safety

## Implemented

- [x] T001: `ParserLimits` profiles (FR-006, FR-007)
- [x] T002: Wire `ParseOptions` and sanitization into all entry points (FR-001 to FR-004) (#438)
- [x] T003: HTML nesting and tag-count guard (FR-005)
- [x] T004: SSRF validation and safe resolution (FR-008, FR-009) (#436)
- [x] T005: Enforce per-collection limits (FR-006) (#554)
- [x] T006: Fuzz targets and CI workflow (NFR-REL-001) (#529)
- [x] T007: Check the input size before decoding (#577)
- [x] T008: Fixed limits for inherited values (FR-010)
- [x] T009: Cover the fuzz crate with Dependabot and `cargo deny` (NFR-SEC-002) (#578)
- [x] T011: Bound JSON Feed strings and extension values while reading (FR-011) (#606, #607)
- [x] T012: Bound markup depth inside XML text elements (FR-011) (#600)
- [x] T013: Per-document budget for JSON Feed extension values (FR-006, FR-011) (#617)
- [x] T014: Byte-accurate `max_text_length` and `max_attribute_length` truncation (FR-006) (#618)

- [x] T015: `ParserLimits` and `ParseOptions` builders, limits in both bindings (FR-012) (#633)
- [x] T016: Resynchronise on mismatched end tags (FR-013) (#641)
- [x] T018: Sanitize kept child markup and media fallback values (FR-001, FR-002, FR-014) (#621)
- [x] T019: Property tests for parser invariants (NFR-REL-002) (#576)

## Plain-text parity

- [x] T020: URL scheme scrub of every URL field (FR-009) (#683)
- [x] T021: Serialization cost pre-flight and single `html5ever` version (FR-005, FR-015, NFR-PERF-001) (#684)
- [x] T022: Plain-text values left unsanitized (FR-016) (#694)
- [x] T023: `ammonia` 4.2.6 for `cite` URLs (FR-004) (#709)
- [x] T024: Refresh yanked dependencies and the fuzz lockfile (NFR-SEC-002) (#689, #710)

## Parser parity

- [x] T025: Plain values without a markup signal stay within FR-017, with a tokenizer property test (#716)

## Open

- [x] T010: Count limit for GeoRSS and GML points (FR-006) (#596)
- [x] T017: Remove the last `unsafe` block and forbid `unsafe_code` in the core and Python crates (#571)

## Backlog batch

- [x] T026: Keep sanitizer output and work proportional to the input (FR-018)
- [x] T027: Destructure cloud, podcast chat and location in the URL scrub (FR-009) (#727)
- [x] T028: Pin the cost oracle behaviour and add tests for reported mutation survivors (#728, #740)
- [x] T029: Per-target fuzz seeds (NFR-REL-001) (#711)
- [x] T030: `ammonia` 4.2.7 (FR-004)
- [x] T031: Complete the mutation run over `util/url_scheme.rs` and `util/html_cost.rs`; accepted survivors in [[safety/spec]] section 9 (#740)

## SSRF formal verification

- [x] T032: Formalize FR-019 (L2): model, oracle ops, statements approved by a human, proofs, in `formal/` (#748)
- [x] T033: Formalize FR-020 (L2): same artifacts for host names (#748)
- [x] T034: Formalize FR-021 (L2): same artifacts for the resolver filter (#748)

## Lookalike text and embedded URL budget

- [x] T035: Escape lookalike markup instead of stripping it (FR-017) (#739)
- [x] T036: Bound the URLs resolved inside one value (FR-018) (#768)

## URL scrub exhaustiveness

- [x] T037: Take every nested result struct apart in the URL scrub and document that `Url` construction does not validate (FR-009) (#722)

## Tag and formatting bounds

- [x] T038: Bound attributes per tag, `<html>` tags and the weight of open formatting elements (FR-005)

## Parser and sanitizer batch

- [x] T039: Keep the text of elements `ammonia` would delete by their SVG or MathML name (FR-022) (#787)
- [x] T040: Check the URL scheme when a `Url` is constructed (FR-009) (#797)

## Blank URLs, pre-flight skip and block-keeping sanitizing

- [x] T041: A blank URL never replaces a good one; containers kept or replaced whole (FR-009) (#801)
- [x] T042: Skip the cost pre-flight where nothing can be cloned (FR-005) (#720)
- [x] T043: `sanitize_feed_keeping_blocks` and `UNWRAPPED_BLOCKS` (FR-023) (#804)

## See Also

- [[MOC-specs]]
