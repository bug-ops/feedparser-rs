---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: text-limits-and-release-ci (namespaces)

> [!info]
> Merged into the spec. Change set: #600, #601, #604.

## ADDED

**FR-006**

> ### FR-006
>
> WHEN a W3C Geo element other than `lat`, `long` or `lon` appears (for example `geo:Point` or
> `geo:SpatialThing`) THE SYSTEM SHALL NOT consume it, so that its coordinate children are read,
> whatever their order, in RSS 2.0, Atom and RSS 1.0 at feed and entry level.
>
> **Priority**: must

## MODIFIED

### Edge cases (6), entities

Old:

> | Unresolvable entity in a namespace element that is read, Media RSS included | `bozo` ([[core-parsing/spec]] FR-006) |

New:

> | Unresolvable entity in any namespace element, read or skipped | `bozo` ([[core-parsing/spec]] FR-006) |
> | Child elements in Dublin Core `title`, `description`, `rights`, `content:encoded`, Media RSS title or description | All text kept ([[core-parsing/spec]] FR-021); other namespace values end at the first child end tag |

### Edge cases (6), empty elements

Old:

> | Empty Dublin Core element in an item | No overwrite and no empty person or tag ([[core-parsing/spec]] FR-019) |

New:

> | Empty Dublin Core, `content:encoded`, licence or `wfw:commentRss` element in an RSS item | No overwrite and no empty person, tag or content ([[core-parsing/spec]] FR-019) |

### Success Criteria

Old:

> `test_namespace_text_bozo.rs` and `test_entity_lang_empty_elements.rs` pass.

New:

> `test_namespace_text_bozo.rs`, `test_entity_lang_empty_elements.rs` and
> `test_nested_text_and_empty_values.rs` pass.

## REMOVED

- Known discrepancy for #604.

## Deviations

- A lone empty `content:encoded` yields no content block (previously one empty block).
- FR-006: both coordinates of a geo wrapper are now read; previously a leading coordinate could be lost.
