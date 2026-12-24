---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: lookalike-text-batch (core-parsing)

> [!info]
> Merged into the spec. Change set: #778 to #785.

## ADDED

### FR-034

~~~text
### FR-034

WHEN the `parse_file` or `parse_url` example gets a first argument THE SYSTEM SHALL parse only that
file or URL and exit non-zero on failure (#780). Without one the demo runs; `parse_file` resolves its
fixtures from `CARGO_MANIFEST_DIR`.

**Priority**: should
~~~

## Deviations

- RSS 1.0 and 2.0 read a channel `<image>` with one reader (#785; no requirement change, RSS 1.0 still reads only `url`, `title`, `link`). An empty child of an RSS 2.0 `<image>` now counts against the nesting limit, as in RSS 1.0 (approved with the plan).
