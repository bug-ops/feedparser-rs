---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (text-processing)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-010: xhtml output: CDATA as escaped text, self-closed non-void elements as empty pairs, void elements once (#640).

## MODIFIED
- FR-006: XML text over `max_text_length` is truncated at a character boundary with `bozo`. Old: the element was abandoned and the field dropped.
- T013, T014 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
