---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: parity-fetch-errors-and-packaging (core-parsing)

> [!info]
> Merged into the spec. Change set: #628, #629, #630, #631, #632, #633, #634, #635, #636, #637, #639, #640, #641, #642.

## ADDED
- FR-023: resync on mismatched end tags (#641); truncation of over-length XML text with `bozo`.
- FR-024: RSS 1.0 channel standard elements matched by qualified name (#642).
- FR-025: `non_exhaustive` public types, constructors, opaque `XmlParseError`, removal of the never-produced `FeedError::{JsonError, UrlError}` and `JsonParseError`, semver gate (#637).

## MODIFIED
- FR-019: the elements formerly listed as not covered (feed-level iTunes text, Media RSS `title`/`description`, summary-from-content fallback, `managingEditor`, `webMaster`, Atom `source` children) now keep earlier values (#639). Old: listed under "Not covered".
- Data model: `Entry.image`. Edge cases, NFR-MNT-001 and Known Discrepancies updated (#639 and #640 gaps removed).
- T036 to T039 ticked.

## Deviations

- Semver CI maps the `breaking-change` label to `major` and no label to `minor` (architect decision; verified against `ci.yml`).
- Types with required fields have `new(..)` constructors and no `Default` (`Generator`, `ItunesCategory`, `PodcastFunding`, `PodcastPerson`, `PodcastTranscript`, `FeedHttpResponse`, `Image`, `Enclosure`, `MediaThumbnail`, `MediaContent`); only `Source` derives `Default`.
- XML over-length text is now truncated at `max_text_length` on a UTF-8 boundary with `bozo` (was: field dropped); approved by the user.
- Node `maxSize` is removed and throws `InvalidArg`; Node `parseUrl*` return Promises; Python `ParserLimits` is keyword-only.
