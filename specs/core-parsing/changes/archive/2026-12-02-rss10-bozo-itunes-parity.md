---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: rss10-bozo-itunes-parity (core-parsing)

> [!info]
> Merged into the spec. Change set: #654, #591.

## MODIFIED

- FR-023: adds the nesting-overflow rule. WHEN `skip_element` or `admit_or_skip_entry` in RSS 1.0 hits `max_nesting_depth` (or ill-formed XML while skipping), THE SYSTEM SHALL set `bozo` (first message wins), drain to the closing tag of the skipped element and continue, as RSS 2.0 and Atom do. Old behaviour: the parse returned `Err` (#654).
- NFR-PERF-002: old text "Parsing does not reserve capacity for `max_entries` entries in advance." New text: the RSS, Atom, RSS 1.0 and JSON Feed parsers reserve `min(max_entries, data_len / 1024)` entries before parsing, with no fixed floor, so a small feed reserves nothing (#591). Partial result, recorded as a known limitation: JSON Feed meets the 9000-entry peak target (60.0 MB to 38.8 MB), RSS peaks at 61.3 MB (40.6 MB before #574) and Atom at 49.1 MB.
- Edge case row added: nesting overflow in RSS 1.0 resynchronises with `bozo`.
- Known Discrepancies: #654 and #591 entries removed.
- Tasks T042, T043 added and ticked (T043 annotated as partial).

## Deviations

- None.
