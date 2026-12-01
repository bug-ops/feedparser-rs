---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: text-limits-and-release-ci (core-parsing)

> [!info]
> Merged into the spec. Change set: #600, #601, #602, #603, #604, #605.

## ADDED

**FR-021**

> ### FR-021
>
> WHEN an element read as text by an XML parser contains child elements THE SYSTEM SHALL consume the
> whole element, so no child is taken for a field of the enclosing feed or entry, and SHALL build the
> value by field kind:
>
> - Prose fields keep the text of the element and of every descendant, in document order; child markup
>   is dropped. Prose fields are titles, subtitles, descriptions, summaries, rights and copyright,
>   Atom `content` and other non-xhtml text constructs, `content:encoded`, iTunes title, subtitle and
>   summary, Media RSS title and description, Dublin Core `title`, `description` and `rights`, image
>   and textInput title and description, and source title and rights.
> - Every other field (ids, URLs, dates, person names and the like) keeps the value up to the first
>   child end tag, so `<author><name>A</name><uri>u</uri></author>` is `A`.
>
> Text inside child elements nested beyond `max_nesting_depth` is dropped and sets `bozo` ("XML
> nesting depth exceeds maximum inside a text element"); direct text, the element, its siblings and
> later items are kept. W3C Geo wrappers are not consumed ([[namespaces/spec]] FR-006).
>
> **Priority**: must

**FR-022**

> ### FR-022
>
> WHEN an Atom text construct or content has `type="xhtml"` THE SYSTEM SHALL strip a wrapper whose
> local name is `div` (`<div/>` gives an empty value) and keep its inner markup. WHEN the first child
> element is not a `div` THE SYSTEM SHALL keep the construct from that element on, markup included,
> and set `bozo` ("xhtml text construct without a div wrapper"). WHEN there is no element at all THE
> SYSTEM SHALL yield an empty value and set the same `bozo`. An XML error before the wrapper is
> reported as "XML parsing error: ...". Text before a non-`div` first element is dropped, and content
> around a `div` wrapper is not handled (#620). Constructs that the parser skips are not checked.
>
> **Priority**: must

## MODIFIED

### FR-006

Old:

> ### FR-006
>
> WHEN an unknown named entity or invalid character reference is found in element text or inside an
> xhtml construct that the RSS 2.0, RSS 1.0 or Atom parser reads, namespace elements included, THE
> SYSTEM SHALL keep it literally and set `bozo`. An earlier, more specific `bozo_exception` is kept;
> otherwise it is "Unresolvable entity in text" or a message naming the affected scope. Only the five
> XML predefined entities and numeric references are resolved; DTD-declared entities are never
> expanded. Text that is not read is not checked (#600, #601, #602).
>
> **Priority**: must

New:

> ### FR-006
>
> WHEN the RSS 2.0, RSS 1.0 or Atom parser meets an unknown named entity or invalid character
> reference in element content, in text it reads as well as in elements it skips or ignores, THE
> SYSTEM SHALL set `bozo`; text that is read keeps the reference literally. An earlier, more specific
> `bozo_exception` is kept; otherwise it is "Unresolvable entity in text" or a message naming the
> affected scope. Only the five XML predefined entities and numeric references are resolved;
> DTD-declared entities are never expanded. Attribute values are outside this requirement.
>
> **Priority**: must

### FR-019

Old:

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

New:

> ### FR-019
>
> WHEN one of the elements below is empty (`<x/>` or `<x></x>`) THE SYSTEM SHALL NOT replace a
> non-empty value set earlier, add empty data or block a later value or fallback, as follows.
>
> | Context | Element | Behaviour when empty |
> |---------|---------|----------------------|
> | RSS 2.0 item | `title`, `description`, `comments`, `pubDate` | The earlier value is kept (`pubDate` also keeps a `dc:date`-derived value); a lone `title` or `description` yields an empty string |
> | RSS 2.0 item | `link` | Adds nothing, also when alone, and does not block the permalink `guid` fallback |
> | RSS 2.0 item | `guid` | An earlier `id` and its `isPermaLink` state are kept. Alone it gives an empty `id`, `guidislink=false` and no `link` fallback |
> | RSS 2.0 item | `author` | The earlier author is kept; a lone element gives `author=""` and no `author_detail`, and does not block `itunes:author` |
> | RSS 2.0 item | `category` | No tag is added when both the term and `domain` are empty |
> | RSS 2.0 item | `itunes:title`, `author`, `subtitle`, `summary`, `episodeType` | Adds nothing; no empty person |
> | RSS 2.0 item | `content:encoded`, `wfw:commentRss`, `creativeCommons:license`, `license` | Adds nothing |
> | RSS 2.0 channel | `title`, `description` | The earlier value is kept; a lone element yields an empty string |
> | RSS 2.0 channel | `link` | Adds nothing |
> | RSS 1.0 item | `title`, `description` | The earlier value is kept; a lone element yields an empty string |
> | RSS 1.0 item | `link` | Adds nothing |
> | Atom entry | `title`, `id`, `summary` | The earlier value is kept |
> | Atom entry | `link` with an empty `href` | Dropped when there is no base URL to stand for it |
>
> Dublin Core elements in RSS 2.0 items, and in the open and close form in RSS 1.0 items: `creator`
> neither replaces an author or earlier creator nor adds a person (a lone one gives `dc_creator=""`);
> `subject` adds no tag, but `dc_subject` records `""`; `rights` does not overwrite (a lone one gives
> `rights=""` and `dc_rights=""`); every other empty element, `contributor`, `title` and
> `description` included, is ignored.
>
> This deliberately differs from Python feedparser, which for most of these fields lets the empty
> element win and loses data. Empty elements elsewhere (Atom feed fields and other Atom entry fields,
> RSS 1.0 channels, RSS channel `ttl`, `docs`, licence and Dublin Core, `itunes:explicit`) are not
> covered (#619).
>
> Outside RSS 2.0 items a self-closing form of the elements above, `link` with its `href` apart, is
> ignored, so only the open and close form yields a lone empty string.
>
> **Priority**: must

### FR-020, second bullet

Old:

> - An empty `xml:lang` on an item clears the root default; a language declared on `<channel>` is
>   still inherited (#605).

New:

> - An empty `xml:lang` on an RSS 2.0 or RSS 1.0 item clears every inherited language: the
>   `<rss>` or `rdf:RDF` default and a language declared on `<channel>`.

### Edge cases (6), child text

Old:

> | Text after a child element inside a text field | Dropped without `bozo` (#600) |

New:

> | Text after a child element inside a prose field | Kept (FR-021) |
> | Child elements inside an id, URL, date or name field | Value ends at the first child end tag (FR-021) |
> | xhtml construct without a `div` wrapper | `bozo` (FR-022) |

### Edge cases (6), empty elements

Old:

> | Empty RSS 2.0 item element after one with a value | The value is kept (FR-019) |

New:

> | Empty element after one with a value | The value is kept in the cases of FR-019 |

### SC-003

Old:

> `test_acceptance_inheritance_bounds.rs`, `test_entity_lang_empty_elements.rs` | pass |

New:

> `test_acceptance_inheritance_bounds.rs`, `test_entity_lang_empty_elements.rs`, `test_nested_text_and_empty_values.rs` | pass |

## REMOVED

- Known discrepancies for #600 to #605.

## Deviations

- FR-006 covers skipped and ignored content, not only text that is read.
- FR-021 keeps all descendant text only for prose fields; other fields keep the value up to the first child end tag (approved).
- FR-021 drops child markup, unlike Python feedparser, because `type="text"` values are not sanitized.
- FR-021 drops inline markup nested beyond `max_nesting_depth` with `bozo` (approved).
- FR-022 keeps non-div content with `bozo` instead of emptying it (approved).
- FR-019: the rules for RSS channel `link` and `description`, every empty Dublin Core element other than `creator`, `subject` and `rights`, and the empty permalink `guid` (`guidislink=false`) were approved by the user.
- FR-020: an empty item `xml:lang` also clears a language declared on `<channel>`, matching Python feedparser.
