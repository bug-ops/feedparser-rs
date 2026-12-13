---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: plain-text-parity (namespaces)

> [!info]
> Merged into the spec. Change set: #696, #697, #714.

## ADDED

### FR-009

WHEN an RSS 2.0 item, RSS 1.0 item or Atom entry has a child that is not a core element of its
format THE SYSTEM SHALL classify it and read it through one shared dispatch, so the three formats
give equal entry fields for equal elements (#714, #697):

- `content:encoded` is the summary fallback, and iTunes elements and `enclosure` are read, in RSS
  1.0 as in RSS 2.0.
- An unprefixed element that is not core (no default namespace, or the format's own) is read as a
  bare iTunes element, then as bare `license`, in all three formats.
- An element bound to an unknown namespace is skipped. In RSS 1.0 an element with an unknown prefix
  is no longer read as `title`, `link` or `description`.

**Priority**: must

### FR-010

WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve RSS 1.0 links against `xml:base`
(#714).

**Priority**: should

### FR-011

WHEN an RSS 0.90 channel writes its elements with a prefix bound to the RSS 0.90 namespace THE
SYSTEM SHALL read them as core elements (#714).

**Priority**: should

## MODIFIED

### FR-002 licence row

Old:

~~~text
| Creative Commons | `creativeCommons:license`, `license` elements (RSS 2.0); `link rel="license"` (Atom) | `license` | yes | yes | no |
~~~

New:

~~~text
| Creative Commons | `creativeCommons:license`, `cc:license` (sets `license` and a `rel="license"` link), bare `license`; `link rel="license"` | `license` | yes | yes | yes |
| Atom in RSS | `atom:link`, `id`, `title`, `summary`, `content`, `category`, `author`, `contributor`, `updated`, `published` and the other core text elements | as for Atom entries ([[core-parsing/spec]] FR-029) | yes | native | yes |
~~~

### FR-002 Media RSS row

Old:

~~~text
| `media_*`, tags, enclosures | yes | yes | channel only |
~~~

New:

~~~text
| `media_*`, tags, enclosures | yes | yes | yes |
~~~

### FR-002 Slash row

Old:

~~~text
| `slash_*`, `wfw_comment_rss` | yes | yes | no |
~~~

New:

~~~text
| `slash_*`, `wfw_comment_rss` | yes | yes | yes |
~~~

### FR-003 matching

Old:

~~~text
canonical URI THE SYSTEM SHALL still recognize them. The other vocabularies are matched by
literal prefix, except the Podcast namespace ([[podcast/spec]] FR-010). The public handlers in
`namespace/cc.rs` are not called by any parser.
~~~

New:

~~~text
canonical URI THE SYSTEM SHALL still recognize them. On item and entry children every
vocabulary of FR-002 is recognized by the URI bound to its prefix (or default namespace) in scope,
where a declaration on the element or an ancestor counts, and by its conventional prefix when no
known URI is bound (FR-009). Feed-level dispatch is per format.
~~~

### Success criteria

Old:

~~~text
`test_nested_text_and_empty_values.rs` pass.
~~~

New:

~~~text
`test_nested_text_and_empty_values.rs`, `test_696_atom_in_rss.rs`,
`test_697_rss10_item_elements.rs` and `test_714_namespace_dispatch.rs` pass.
~~~

### Agent boundaries

Old:

~~~text
- Use the helpers in `parser/common.rs` for tag matching.
~~~

New:

~~~text
- Add item and entry namespace support in the shared dispatch (`parser/item_ns.rs`), never in one
  format parser.
- Use the helpers in `parser/common.rs` for tag matching.
~~~

### Open items

Old:

~~~text
- A polygon truncated by `max_geo_points` may be left unclosed.
~~~

New:

~~~text
- A polygon truncated by `max_geo_points` may be left unclosed.
- Prefixes declared inline on children of `media:group` and `media:content` are missed (#724).
- `media:keywords` are not exposed as tags (#726).
- Feed-level namespace dispatch is written separately per format (#723).
~~~

## REMOVED

(none)

## Deviations

- `http://backend.userland.com/rss2` counts as RSS 2.0's own namespace, so bare-name fallbacks apply under it.
- An empty `dc:*` element is still recorded only in RSS.
