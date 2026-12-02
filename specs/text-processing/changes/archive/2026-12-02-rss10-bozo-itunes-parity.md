---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: rss10-bozo-itunes-parity (text-processing)

> [!info]
> Merged into the spec. Change set: #590.

## MODIFIED

- FR-001: a document without a BOM that starts with `3C 00 00 00` (UTF-32LE) or `00 00 00 3C` (UTF-32BE) is decoded as UTF-32, checked after the UTF-32 BOM and before the UTF-16 heuristics and any header or declaration label (#590).
- Edge case "UTF-32 without a BOM: Not sniffed" replaced by the new rule.
- Known Discrepancies: #590 entry removed. Task T011 ticked.

## Deviations

- None.
