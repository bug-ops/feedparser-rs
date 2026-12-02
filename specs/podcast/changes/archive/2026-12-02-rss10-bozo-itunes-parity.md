---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: rss10-bozo-itunes-parity (podcast)

> [!info]
> Merged into the spec. Change set: #655, #656, #657.

## MODIFIED

- FR-001: every nested `itunes:category` becomes a tag, in document order, bounded by `max_tags`; `ItunesCategory.subcategory` holds the first nested one. Old behaviour: only the first subcategory was kept (#655).
- FR-001: an `itunes:category` without `text` adds no tag or category, but its nested categories are processed as top-level categories, at any depth and without recursion. Old behaviour: the nested categories were dropped (#656).
- FR-003: a feed-level `itunes:image` always replaces the RSS `<image>` regardless of document order (#657).
- Edge case `itunes:category` without `text` rewritten.
- Known Discrepancies: #655 and #656 entries removed; #657 recorded as a deviation.
- Tasks T015, T016, T017 added and ticked.

## Deviations

- #657 deliberately deviates from Python feedparser 6.0.14, where the last of `itunes:image` and `<image>` in document order wins. The rule comes from #287 and is pinned by `test_itunes_image_wins_over_rss_image_in_any_order`.
