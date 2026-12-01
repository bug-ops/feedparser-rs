---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: feed-text-and-language-fixes (namespaces)

> [!info]
> Merged into the spec. Change set: #585, #587, #588.

## MODIFIED

### Edge cases (6)

Old:

> | Unresolvable entity in a Media RSS element without a dedicated handler (for example `media:keywords`) | `bozo`; `media:title`, `description`, `rating` and `credit` in RSS 2.0 set none (#588) |

New:

> | Unresolvable entity in a namespace element that is read, Media RSS included | `bozo` ([[core-parsing/spec]] FR-006) |
> | Empty Dublin Core element in an item | No overwrite and no empty person or tag ([[core-parsing/spec]] FR-019) |
> | Empty `dc:language` in an RSS 2.0 channel | Ignored ([[core-parsing/spec]] FR-020); RSS 1.0 keeps `""` (#612) |

### Known discrepancies (9)

Old:

> - GeoRSS and GML line and polygon points have no count limit (#596).

New:

> - GeoRSS and GML line and polygon points have no count limit (#596).
> - Empty `content:encoded`, `creativeCommons:license` and `wfw:commentRss` item elements still
>   overwrite or add empty data (#604).

## Deviations

None.
