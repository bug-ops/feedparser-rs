---
tags:
  - sdd
  - delta
  - core-parsing
created: 2026-12-14
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: Core parsing (parser-parity-ci-mise)

Issues: #717, #718, #719, #723, #730.

## ADDED

### FR-032

WHEN an RSS 2.0 item, an Atom feed, entry or `source` child is compared with the core elements of
its format THE SYSTEM SHALL accept an unprefixed name, or the local name of a prefix bound in scope to the format's
own namespace (#717). Namespace URIs are compared as feeds misspell them: `http` or `https`, with or
without the trailing slash, ignoring ASCII case. The Atom namespaces are
`http://www.w3.org/2005/Atom` and `http://purl.org/atom/ns#`, so prefixed Atom feeds are read and a
misspelled URI keeps titles and entries.

An Atom entry boundary follows the reader's implied-end rule instead (FR-023): an `entry` with an
unbound prefix is still an entry, while an unbound core child such as `<x:title>` is skipped. Both
documents set `bozo` ("Undeclared namespace prefix").

**Priority**: must

### FR-033

WHEN an `item` is a direct child of the `<rss>` root THE SYSTEM SHALL read it as a channel item
(#718). A missing `channel` alone sets no `bozo`. In the recovery pass of FR-023 the `rss` element
holds the items when no `channel` is open, so items that follow an unclosed `<item>` in a
channel-less document are extracted.

**Priority**: must

## MODIFIED

### FR-002

Old:

> | `feed` | `xmlns="http://purl.org/atom/ns#"` | `atom03` |

New:

> | `feed` | the root's own namespace (default, or that of its prefix) is `http://purl.org/atom/ns#` | `atom03` |

### FR-028

Old:

> root element" unless the parser recorded a reason). `detect_format` reports the same format (#700).

New:

> root element" unless the parser recorded a reason). `detect_format` reports the same format (#700).
>
> A candidate is a root only when no element opened before it is closed after it (#719). An element
> that is never closed therefore opens no level and cannot hide the root, while a feed quoted inside
> properly closed markup stays unrecognized. Names are matched per element, ignoring ASCII case;
> comments, CDATA, `script` and `style` content, void and self-closed tags open nothing. The search
> is linear in the input and tracks at most 65536 distinct element names; further names open no level.

### FR-029

Old:

> WHEN an RSS 2.0 channel holds `atom:id` or `atom:author` THE SYSTEM SHALL set

New:

> WHEN an RSS 2.0 or RSS 1.0 channel holds `atom:id` or `atom:author` THE SYSTEM SHALL set

### Edge cases

Old:

> | `<rss>` without `<channel>` before end of file | `bozo`, "Feed is truncated or has unclosed XML elements" |

New:

> | Well-formed `<rss>` without a `<channel>`, empty included | Root items read, no `bozo` (FR-033) |
> | Truncated `<rss>` without a `<channel>` | `bozo`, "Root element is not closed" (FR-027) |

## REMOVED

### Open item #717

> - A prefixed Atom feed (`<a:feed xmlns:a=...>`) yields no entries with `bozo=false` (#717).

### Open item #718

> - RSS items outside a `channel` are dropped and the document is reported as truncated (#718).

### Open item #719

> - The feed root is not found when an unclosed element precedes it (#719).

### Open item #723

> - Feed-level namespace dispatch is written separately per format (#723).
