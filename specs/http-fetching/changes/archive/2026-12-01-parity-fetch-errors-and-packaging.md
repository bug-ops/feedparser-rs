---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (http-fetching)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-008: typed `FetchError` (`Status`, `BlockedAddress`, `TooManyRedirects`, `BodyTooLarge`, `InvalidHeader`, `InvalidUrl`, `Transport`) (#634).

## MODIFIED
- FR-003 and FR-007: `FeedError::Http` replaced by `FeedError::Fetch(FetchError)`; `get` still returns `Ok` for any status. `http::validate_url` returns `FetchError`. T006 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
