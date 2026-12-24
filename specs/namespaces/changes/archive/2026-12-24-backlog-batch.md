---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: backlog-batch (namespaces)

> [!info]
> Merged into the spec. Change set: #741.

## MODIFIED

### FR-013

Old:

~~~text
WHEN a child of `media:group`, `media:content` or `itunes:category` carries a prefix THE SYSTEM
SHALL resolve it by the declarations in scope, inline ones included (#724). A prefix that the root
binds to a known vocabulary and an inner element rebinds to an unknown namespace is foreign there
and SHALL NOT fall back to its conventional meaning.
~~~

New:

~~~text
WHEN an element at any position (feed, channel, item, entry, source, and children of `media:*` and
`itunes:category`) is classified THE SYSTEM SHALL resolve its prefix by the declarations in scope,
inline ones included (#724). If the bound URI is not a known one (unknown, alias, misspelled or
empty), the conventional prefix applies; a URI of another known vocabulary, or of the feed format
itself, wins over the prefix. No element is skipped because a prefix was rebound (#741).
~~~

### Section 6

Old:

~~~text
| Conventional prefix rebound to an unknown namespace inside `media:*` or `itunes:category` | Element foreign, not read (FR-013) |
~~~

New:

~~~text
| Conventional prefix rebound to an unknown namespace, at any position | Conventional meaning, element read (FR-013) |
~~~

## REMOVED

- Section 9 item on #741.

## Deviations

- The lenient rule was chosen by the user over the stricter one first implemented; the `test_724` assertion for a rebound `media:group` child is reversed.
