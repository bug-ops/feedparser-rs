---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: feed-text-and-language-fixes (core-parsing)

> [!info]
> Merged into the spec. Change set: #585, #586, #587, #588.

## ADDED

**FR-018**

> ### FR-018
>
> WHEN an Atom `<entry/>` or an RSS 2.0 or RSS 1.0 `<item/>` is self-closing THE SYSTEM SHALL produce
> the same entry as for the open and close form, attributes included, subject to FR-013, and consume
> no following sibling.
>
> **Priority**: must

**FR-019**

> ### FR-019
>
> WHEN an element in an RSS 2.0 item is empty (`<x/>` or `<x></x>`) THE SYSTEM SHALL NOT replace a
> non-empty value set earlier, as follows. A lone empty element still yields an empty string.
>
> | Element | Behaviour when empty |
> |---------|----------------------|
> | `title`, `description`, `comments`, `link`, `pubDate` | The earlier value is kept (`pubDate` also keeps a `dc:date`-derived value); no empty link is added |
> | `guid` | The earlier `id` and its `isPermaLink` state are kept |
> | `author` | The earlier author is kept; a lone element gives `author=""` and no `author_detail` |
> | `category` | No tag is added when both the term and `domain` are empty |
>
> Dublin Core elements in RSS 2.0 items, and in the open and close form in RSS 1.0 items: `creator`
> neither replaces an author or earlier creator nor adds a person (a lone one gives `dc_creator=""`);
> `contributor` adds no person; `subject` adds no tag, but `dc_subject` records `""`; `rights` does
> not overwrite; the other elements only fill missing values.
>
> This deliberately differs from Python feedparser for `link`, `pubDate` and `dc:creator`, where an
> empty element wins and loses data. Not covered: RSS 1.0 core elements, RSS channels and Atom entries
> (#603); other namespace elements and blocked fallbacks (#604).
>
> **Priority**: must

**FR-020**

> ### FR-020
>
> WHEN the RSS 2.0 `<rss>` root has a non-empty `xml:lang` THE SYSTEM SHALL use it as the default
> language of channel and item text constructs, and as `feed.language` only if neither `<language>`
> nor `<dc:language>` sets one.
>
> - `<channel xml:lang>` overrides the root for text constructs, not for `feed.language`; an empty
>   value clears the root default.
> - An empty `xml:lang` on an item clears the root default; a language declared on `<channel>` is
>   still inherited (#605).
> - An empty `<language>` or `<dc:language>` in an RSS 2.0 channel is ignored: it sets no empty
>   string and overwrites no value.
>
> **Priority**: must

## MODIFIED

### FR-006

Old:

> WHEN an unknown named entity or invalid character reference is found THE SYSTEM SHALL keep it
> literally and set `bozo`. Only the five XML predefined entities and numeric references are
> resolved; DTD-declared entities are never expanded.

New:

> WHEN an unknown named entity or invalid character reference is found in element text or inside an
> xhtml construct that the RSS 2.0, RSS 1.0 or Atom parser reads, namespace elements included, THE
> SYSTEM SHALL keep it literally and set `bozo`. An earlier, more specific `bozo_exception` is kept;
> otherwise it is "Unresolvable entity in text" or a message naming the affected scope. Only the five
> XML predefined entities and numeric references are resolved; DTD-declared entities are never
> expanded. Text that is not read is not checked (#600, #601, #602).

### FR-013

Old:

> WHEN the entry count exceeds `max_entries` THE SYSTEM SHALL drop the excess and set `bozo`.

New:

> WHEN the entry count exceeds `max_entries` THE SYSTEM SHALL drop the excess and set `bozo`.
> Self-closing entries and items count like any other.

### Edge cases (6)

Old:

> | Self-closing RSS `<item/>` or Atom `<entry/>` | No entry is produced (#586) |
> | Empty RSS item element after one with a value | The value is overwritten (#585) |

New:

> | Self-closing RSS `<item/>` or Atom `<entry/>` | An entry is produced (FR-018) |
> | Empty RSS 2.0 item element after one with a value | The value is kept (FR-019) |
> | Text after a child element inside a text field | Dropped without `bozo` (#600) |

## REMOVED

- Known discrepancies for #587 and #588.

## Deviations

- FR-006 applies to every text read and xhtml construct, not only the sites listed in #588 (the issue asks to review the remaining callers).
- FR-019 differs from Python feedparser for `link`, `pubDate` and `dc:creator`.
- FR-020 also ignores an empty RSS 2.0 `<language>` or `<dc:language>` and lets an empty `xml:lang` on `<channel>` or an item clear the root default.
