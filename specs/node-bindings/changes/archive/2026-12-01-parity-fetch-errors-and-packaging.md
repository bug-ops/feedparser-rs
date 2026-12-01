---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[node-bindings/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (node-bindings)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-008: `parseUrl*` return Promises (#636). FR-009: `Entry.image` (#635).

## MODIFIED
- FR-006: `FeedError` has no JSON or URL variants any more; the mapping lists XML, format, encoding, I/O, fetch and unknown errors.
- FR-003 and FR-004: `ParseOptions.limits` replaces `maxSize`, which throws `InvalidArg` (#633). Old: `maxSize`, the only limit.
- FR-006: fetch rejections carry `name='FetchError'` and per-variant `code` (#634).
- NFR-POR-001: one npm package with five binaries, pack and clean-install gate, `pipefail` publish (#628, #629). T007 to T012 ticked.

## REMOVED
- `maxSize` option and `DEFAULT_MAX_FEED_SIZE` export; the "only `maxSize` is configurable" discrepancy.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
