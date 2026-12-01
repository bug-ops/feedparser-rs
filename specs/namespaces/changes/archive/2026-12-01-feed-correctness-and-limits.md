---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: feed-correctness-and-limits (namespaces)

> [!info]
> Merged into the spec. Change set: #551 to #554, #556 to #558, #563, #564, #574, #577, #578, #580 to #584.

## ADDED

**FR-005**

> ### FR-005
>
> WHEN the Dublin Core, Content or Media RSS handlers add to a collection THE SYSTEM SHALL stop at the
> `ParserLimits` value (`max_authors`, `max_contributors`, `max_tags` for tags and `dc_subject`,
> `max_content_blocks`) and drop extra items without `bozo`. The public handlers take the limits as a
> parameter.
>
> **Priority**: must

**Edge cases**

> | Self-closing text element in an RSS 2.0 item | Same as the empty open/close form ([[core-parsing/spec]] FR-017) |
> | Unresolvable entity in a Media RSS element without a dedicated handler (for example `media:keywords`) | `bozo`; `media:title`, `description`, `rating` and `credit` in RSS 2.0 set none (#588) |
> | Very long line or polygon | No point count limit (#596) |

## MODIFIED

### FR-003

Old:

> literal prefix. The public handlers in `namespace/cc.rs` are not called by any parser.

New:

> literal prefix, except the Podcast namespace ([[podcast/spec]] FR-010). The public handlers in
> `namespace/cc.rs` are not called by any parser.

### Success criteria

Old:

> `test_threading_namespace.rs` pass.

New:

> `test_threading_namespace.rs`, `test_acceptance_collection_limits.rs` and
> `test_namespace_text_bozo.rs` pass.

### Known #554

Old:

> - Dublin Core, Content and Media RSS handlers do not apply collection limits (#554).

New:

> - GeoRSS and GML line and polygon points have no count limit (#596).

## REMOVED

None.

## Deviations

None.
