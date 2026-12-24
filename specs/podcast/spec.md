---
aliases:
  - iTunes and Podcast 2.0
  - Podcast Chat Podping ValueTimeSplit
tags:
  - sdd
  - spec
  - podcast-namespace
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: iTunes and Podcast 2.0

## 1. Overview

Expose podcast metadata from the iTunes namespace and the
[Podcast namespace](https://github.com/Podcastindex-org/podcast-namespace/blob/main/docs/1.0.md).

### Out of Scope

Chat client behaviour, Podping network verification, payment execution, fetching feeds referenced
by `remoteItem`, `podcast:liveItem` (not parsed).

## 2. User Stories

### US-001: Podcast app metadata

AS A podcast app developer I WANT typed episode and show metadata SO THAT I can render them.

### US-002: Value-for-value

AS A payment-capable app developer I WANT `podcast:value` recipients and time splits SO THAT I
can route payments by playback window.

```
GIVEN a podcast:value with a valueTimeSplit holding valueRecipient children and another holding a remoteItem
WHEN parsed from RSS 2.0
THEN time_splits has two entries with recipients and remote_item respectively
```

## 3. Functional Requirements

### FR-001

WHEN iTunes elements appear in RSS 2.0 or Atom THE SYSTEM SHALL populate `ItunesFeedMeta`
(author, owner, categories with subcategory, explicit, image, keywords, type, complete,
new-feed-url, subtitle, summary, block) and `ItunesEntryMeta` (title, author, duration,
explicit, image, episode, season, episodeType, subtitle, summary). RSS 1.0 items read the iTunes
entry elements too, also written without a prefix ([[namespaces/spec]] FR-009); RSS 1.0 channels
read the iTunes feed elements and apply the same promotions ([[namespaces/spec]] FR-012, #723). `categories` and `keywords` hold at most `max_tags` items; extra ones are dropped without
`bozo`.
Every nested `itunes:category` becomes a tag, in document order and within `max_tags`;
`ItunesCategory.subcategory` holds the first nested one (#655). An `itunes:category` without
`text` adds no tag or category itself, but its nested categories are processed as top-level
categories at any depth, without recursion (#656). A child category (open or self-closing) deeper than
`max_nesting_depth` is skipped with its subtree and sets `bozo` ("XML nesting depth exceeds
maximum"); the data read before it and the rest of the feed are kept (#660).

**Priority**: must

### FR-002

WHEN `itunes:explicit` is `yes`, `true` or `explicit` (case-insensitive) THE SYSTEM SHALL
report true; any other value reports no value.

**Priority**: must

### FR-003

WHEN iTunes `subtitle` or `summary` are non-empty THE SYSTEM SHALL promote them to the common
`subtitle` and `summary`, independently of element order. In RSS 2.0 and Atom a channel `itunes:image`
always overrides `image`, regardless of document order (#657), and the feed author falls back, post-parse and shared by both dialects, to the
native author, then the `itunes:owner` name, then `itunes:author` (#631); the owner fills
`publisher_detail` only when it is unset. An Atom feed does not copy `itunes:summary` into
`subtitle` when no subtitle exists (#632).

**Priority**: should

### FR-004

WHEN parsing an RSS 2.0 or RSS 1.0 channel or an Atom feed THE SYSTEM SHALL populate `PodcastMeta` from `guid`, `funding`,
`person`, `value`, `medium`, `locked` (with `owner`), `location`, `podroll`/`remoteItem`, `txt`,
`updateFrequency`, `follow`, `chat` and `podping`.

**Priority**: must

### FR-005

WHEN parsing an RSS 2.0 or RSS 1.0 item or an Atom entry THE SYSTEM SHALL populate
`PodcastEntryMeta` (and `podcast_transcripts`, `podcast_persons`) from `transcript`, `person`
(default role `host`), `chapters`, `soundbite`, `medium`, `season`, `episode`,
`alternateEnclosure` (with `source` and `integrity`), `value`, `location`, `socialInteract`, `txt`,
`follow` and `chat`. The `integrity` value is the element text, else the `value` attribute.

**Priority**: must

### FR-006

WHEN `podcast:chat` lacks a non-empty `server` or `protocol` THE SYSTEM SHALL skip it without
`bozo`. Channel and item chats are kept separately; several per level are collected.

**Priority**: must

### FR-007

WHEN channel `podcast:podping` has `usesPodping` equal to `true` or `false` (case-insensitive)
THE SYSTEM SHALL set `podping_uses_podping`; the first valid occurrence wins; anything else
leaves it unset without `bozo`.

**Priority**: must

### FR-008

WHEN `podcast:value` contains `valueTimeSplit` THE SYSTEM SHALL record `start_time` and
`duration` (both required, finite `f64`), `remote_start_time` (default 0), `remote_percentage`
(default 100, clamped to 0..100), recipients and the first `remoteItem`. A split without the
required attributes is skipped without `bozo`. Recipients and `remoteItem` are both kept if a
feed supplies both.

**Priority**: must

### FR-009

WHEN a podcast collection reaches its `max_podcast_*` or `max_value_recipients` limit THE SYSTEM
SHALL ignore further elements without `bozo`.

**Priority**: must

### FR-010

WHEN matching Podcast namespace elements THE SYSTEM SHALL accept the `podcast:` prefix whatever it
is bound to, and any other prefix only when it is bound to
`https://podcastindex.org/namespace/1.0`. Local names match exactly. Children of `podroll`,
`alternateEnclosure`, `value` and `valueTimeSplit` carry their container's prefix. Self-closing
elements are handled and consume no following sibling.

**Priority**: must

### FR-011

WHEN a Podcast element in Atom or RSS 1.0 has malformed attributes THE SYSTEM SHALL set `bozo`
("Malformed XML attributes"), keeping an earlier reason.

**Priority**: should

### FR-012

WHEN iTunes elements in an RSS 2.0 item are empty THE SYSTEM SHALL follow [[core-parsing/spec]]
FR-019 for `title`, `author`, `subtitle`, `summary` and `episodeType`. WHEN iTunes `title`,
`subtitle` or `summary` contain child elements THE SYSTEM SHALL keep their markup, and WHEN a podcast
funding message or soundbite title does, only the text ([[core-parsing/spec]] FR-021, #622).

**Priority**: must

### FR-013

WHEN an item or entry has a non-blank `itunes:image` `href` THE SYSTEM SHALL set `Entry.image`
from it (trimmed); a blank `href` never replaces an earlier image. The enclosure link stays
([[json-feed/spec]] FR-003 sets the same field from a JSON Feed `image`) (#635).

**Priority**: must

### FR-014

WHEN a feed or item holds `itunes:keywords` THE SYSTEM SHALL also add each non-empty comma-separated
term as a tag with scheme `http://www.itunes.com/` and no label, within `max_tags`, skipping a tag
already present; the iTunes `keywords` list is unchanged (#706).

**Priority**: must

### FR-015

WHEN a podcast number is not finite (`NaN`, infinity) THE SYSTEM SHALL ignore it, so results
round-trip through `serde` (#707).

**Priority**: should

### FR-016

WHEN an `itunes:image` `href` has a scheme that is not acceptable ([[safety/spec]] FR-009) THE
SYSTEM SHALL NOT let it replace an acceptable one already stored, at feed and item level, and the
feed-level promotion (FR-003) SHALL NOT replace an acceptable, non-empty `image` URL with it (#796).
A lone rejected `href` still gives `""` in `itunes.image` and, when the feed has no other image,
in `image`. A blank
or rejected `podcast:chapters` `url` or `itunes:new-feed-url` likewise never replaces a good one
([[safety/spec]] FR-009, #801).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-REL-001

Malformed podcast elements are skipped; they never cause a panic.

## 5. Data Model

Types in `types/podcast.rs`. Notable: `PodcastValue { type_, method, suggested, recipients,
time_splits }`, `PodcastValueTimeSplit`, `PodcastChat { server, protocol, account_id, space }`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Self-closing `<podcast:valueTimeSplit .../>` | Skipped even with `startTime` and `duration` |
| Split with start and end tags but no children | Kept with empty recipients |
| Feed binds the namespace to another prefix | Recognized (FR-010) |
| Non-canonical prefix bound to another URI | Ignored |
| Longer name sharing a known prefix, such as `podcast:guidance` | Not read as `guid` |
| Self-closing `podcast:person` | Ignored |
| Empty feed-level iTunes text element | Keeps the earlier value ([[core-parsing/spec]] FR-019, #639) |
| `itunes:category` without `text` | Adds no tag; its nested categories are processed as top-level (FR-001) |
| RSS `<image>` with a good URL and a `javascript:` `itunes:image`, in either order | `image` keeps the good URL (FR-016) |

## 7. Success Criteria

`test_podcast_namespace.rs`, `test_acceptance_podcast_ns.rs`, `test_podcast_stream_position.rs`,
`test_itunes_category_limit.rs`, `test_655_itunes_category_nested.rs`, `test_660_itunes_category_depth.rs`, `test_631_atom_itunes_author.rs`, `test_635_entry_image.rs`, `test_nested_text_and_empty_values.rs`, `test_706_itunes_keywords_tags.rs`, `acceptance_796_bad_image.rs`, `acceptance_796_bad_image_holdout.rs`, parser unit tests and the binding tests pass.

## 8. Agent Boundaries

### Always
- Add a `ParserLimits` field for every new podcast collection.
- Expose new data in both bindings.

### Ask First
- Changing numeric types or public struct shapes.

### Never
- Fetch anything referenced by a feed during parsing.

## 9. Known Discrepancies and Open Items

- Deliberate deviation from Python feedparser 6.0.14 (#657, rule from #287): a feed-level `itunes:image` always replaces the RSS `<image>`, where Python lets the last element in document order win. Pinned by `test_itunes_image_wins_over_rss_image_in_any_order`.
- The draft required a childless split to be kept; the self-closing form is dropped.
- The draft's open questions are resolved: `f64` fields; limits `max_podcast_chat` and
  `max_podcast_value_time_splits`; both recipients and `remoteItem` parsed. Item-level
  `podcast:value` was added later (#466).
- [NEEDS CLARIFICATION: whether `podcast:liveItem` support is wanted.]
- `PodcastMeta::transcripts` exists but no parser fills it; channel-level `podcast:transcript` is
  ignored. [NEEDS CLARIFICATION: parse it or remove the field.]
- Podcast text fields are not HTML-sanitized (see [[safety/spec]]).

## See Also

- [[MOC-specs]]
