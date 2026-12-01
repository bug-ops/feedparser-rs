---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: feed-correctness-and-limits (json-feed)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-009, FR-010**

> ### FR-009
>
> WHEN input starts (after ASCII whitespace) with `{` THE SYSTEM SHALL scan it, without building a
> document tree and without a size cap of its own, for the top-level `version` key. The last value
> read before the scan ends or meets its first syntax error decides: `https://jsonfeed.org/version/1`
> gives `json10`, `https://jsonfeed.org/version/1.1` gives `json11`; no value, a non-string value or
> any other string gives an unknown format. Escaped spellings of the key and URL match. Detection does
> not validate: trailing or malformed content does not change the result, and the parser reports it
> with `bozo` (FR-001).
>
> **Priority**: must
>
> ### FR-010
>
> WHEN collections are filled THE SYSTEM SHALL truncate each at its own limit without `bozo`: authors
> `max_authors`, tags `max_tags`, feed links `max_links_per_feed`, entry links
> `max_links_per_entry`, content `max_content_blocks`, attachments `max_enclosures`.
>
> **Priority**: must

**Edge cases**

> | Truncated or malformed JSON after a valid `version` | Reported as JSON Feed by detection; parsing gives `bozo`, "JSON parse error: ...", no entries |
> | Input over `max_feed_size_bytes` | `Err(InvalidFormat)` ([[core-parsing/spec]] FR-014) |

**Success criteria**

> | SC-002 | `test_acceptance_detection_decoding.rs`, `test_acceptance_collection_limits.rs` | pass |

## MODIFIED

### FR-002

Old:

> `author`; `language`; `expired: true`

New:

> `author`; `language` (up to 64 bytes); `expired: true`

### FR-004

Old:

> ### FR-004
>
> WHEN an item has no authors THE SYSTEM SHALL inherit the feed authors; WHEN an item has no
> `language` it SHALL use the feed language for its text constructs.
>
> **Priority**: must

New:

> ### FR-004
>
> WHEN an item has no authors THE SYSTEM SHALL inherit the feed authors, within the size limit of
> [[safety/spec]] FR-010; WHEN an item has no `language` it SHALL use the feed language for its text
> constructs. A feed or item `language` longer than 64 bytes is treated as absent.
>
> **Priority**: must

### Known: limits

Old:

> - Authors, tags, links, content and enclosures are bounded by `max_entries`, not by their own
>   limits (#554). `id`, `url`, `external_url` and date strings are not truncated.

New:

> - `id`, `url`, `external_url` and date strings are not truncated.
> - The parser builds a full `serde_json::Value` tree of the document (#594).

### Known: decoding

Old:

>   JSON bodies, but an `encoding=` text within the first 512 bytes is still honoured (#563).

New:

>   JSON bodies, and JSON content is never read as an XML declaration.

## REMOVED

**Known #552**

> - Valid feeds over 1 MiB can be missed at detection (#552).

## Deviations

- The detection scan does not call end-of-input validation: trailing or malformed content does not affect format selection, the JSON parser gives the diagnostic, and `detect_format` no longer validates.
