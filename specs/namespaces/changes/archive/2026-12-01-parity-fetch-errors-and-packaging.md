---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (namespaces)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-007: shared iTunes and Media RSS parsing for RSS 2.0 and Atom (#632).
- FR-008: RSS 1.0 channel keeps native `title`/`description` (#642).

## MODIFIED
- FR-002 table: Media RSS in RSS 1.0 is parsed at channel level. Known Discrepancies: the #639 line is removed. T012, T013 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
