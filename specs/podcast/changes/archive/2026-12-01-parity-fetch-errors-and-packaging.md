---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (podcast)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-013: `Entry.image` from `itunes:image` (#635).

## MODIFIED
- FR-003: author fallback (native, owner name, `itunes:author`) is post-parse and shared by RSS 2.0 and Atom (#631); Atom no longer copies `itunes:summary` into `subtitle` (#632). Old: Atom `itunes:author` won over `itunes:owner`.
- Known Discrepancies: the #639 line is removed. T013, T014 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
