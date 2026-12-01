---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[podcast/spec]]"
---

# Delta: feed-correctness-and-limits (podcast)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-010, FR-011**

> ### FR-010
>
> WHEN matching Podcast namespace elements THE SYSTEM SHALL accept the `podcast:` prefix whatever it
> is bound to, and any other prefix only when it is bound to
> `https://podcastindex.org/namespace/1.0`. Local names match exactly. Children of `podroll`,
> `alternateEnclosure`, `value` and `valueTimeSplit` carry their container's prefix. Self-closing
> elements are handled and consume no following sibling.
>
> **Priority**: must
>
> ### FR-011
>
> WHEN a Podcast element in Atom or RSS 1.0 has malformed attributes THE SYSTEM SHALL set `bozo`
> ("Malformed XML attributes"), keeping an earlier reason.
>
> **Priority**: should

## MODIFIED

### FR-001

Old:

> elements.
>
> **Priority**: must
>
> ### FR-002

New:

> elements. `categories` and `keywords` hold at most `max_tags` items; extra ones are dropped without
> `bozo`.
>
> **Priority**: must
>
> ### FR-002

### FR-004

Old:

> WHEN parsing an RSS 2.0 channel THE SYSTEM SHALL populate

New:

> WHEN parsing an RSS 2.0 or RSS 1.0 channel or an Atom feed THE SYSTEM SHALL populate

### FR-005

Old:

> ### FR-005
>
> WHEN parsing an RSS 2.0 item THE SYSTEM SHALL populate `PodcastEntryMeta` (and
> `podcast_transcripts`, `podcast_persons`) from `transcript`, `person` (default role `host`),
> `chapters`, `soundbite`, `medium`, `season`, `episode`, `alternateEnclosure` (with `source` and
> `integrity`), `value`, `location`, `socialInteract`, `txt`, `follow` and `chat`.
>
> **Priority**: must

New:

> ### FR-005
>
> WHEN parsing an RSS 2.0 or RSS 1.0 item or an Atom entry THE SYSTEM SHALL populate
> `PodcastEntryMeta` (and `podcast_transcripts`, `podcast_persons`) from `transcript`, `person`
> (default role `host`), `chapters`, `soundbite`, `medium`, `season`, `episode`,
> `alternateEnclosure` (with `source` and `integrity`), `value`, `location`, `socialInteract`, `txt`,
> `follow` and `chat`. The `integrity` value is the element text, else the `value` attribute.
>
> **Priority**: must

### Edge: prefix

Old:

> | Feed binds the namespace to another prefix | Ignored (#557) |
> | `podcast:` elements in Atom or RSS 1.0 | Ignored (#557) |

New:

> | Feed binds the namespace to another prefix | Recognized (FR-010) |
> | Non-canonical prefix bound to another URI | Ignored |
> | Longer name sharing a known prefix, such as `podcast:guidance` | Not read as `guid` |
> | Self-closing `podcast:person` | Ignored |

### Success criteria

Old:

> `test_podcast_namespace.rs`, parser unit tests and the binding tests pass.

New:

> `test_podcast_namespace.rs`, `test_acceptance_podcast_ns.rs`, `test_podcast_stream_position.rs`,
> `test_itunes_category_limit.rs`, parser unit tests and the binding tests pass.

### Known: draft

Old:

> - The former draft 001 assumed namespace-URI detection; the code matches the literal prefix.

New:

> - `parse_itunes_category` exceeds the 100-line function limit (#592).

## REMOVED

None.

## Deviations

- The `podcast:integrity` value comes from the element text, else the `value` attribute.
- `itunes.categories` and `itunes.keywords` are limited by `max_tags`.
