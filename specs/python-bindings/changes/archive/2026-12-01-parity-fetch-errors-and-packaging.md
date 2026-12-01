---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (python-bindings)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-009: GIL released around core calls (#630). FR-010: `entry.image` (#635).

## MODIFIED
- FR-006: `FeedError` has no JSON or URL variants any more; the mapping lists XML, format, encoding, I/O, fetch and unknown errors.
- FR-003: `ParserLimits` is keyword-only with all 29 limits and `strict()`/`permissive()`; default feed size 104857600 (#633). Old: nine limits, 100000000.
- FR-006: fetch failures raise the `FetchError` hierarchy (a `RuntimeError` subclass) (#634). T011 to T014 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
