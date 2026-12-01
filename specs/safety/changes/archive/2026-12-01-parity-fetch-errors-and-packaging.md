---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (safety)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-012: `ParserLimits`/`ParseOptions` builders, `non_exhaustive`, limits exposed in both bindings (#633).
- FR-013: `XmlReader` name stack, resync on mismatched or stray end tags, cap at `max_nesting_depth` (#641).

## MODIFIED
- FR-006: XML text truncation with `bozo`. FR-008: typed `SsrfRejection` / `UrlRejection`. Edge cases and success criteria updated. T015, T016 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
