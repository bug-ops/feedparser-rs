---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: text-limits-and-release-ci (json-feed)

> [!info]
> Merged into the spec. Change set: #606, #607.

## ADDED

**FR-012**

> ### FR-012
>
> WHEN a JSON string is copied into the result THE SYSTEM SHALL apply `max_text_length` once, while
> reading, without setting `bozo`:
>
> - Free text is truncated: titles, description, summary, `content_html`, `content_text`, tags,
>   author names and attachment titles.
> - Identifiers, URLs (hubs and `feed_url` included), dates, MIME and hub types and language tags
>   longer than the limit are dropped, as if absent.
> - `version` is exempt, so a tight limit cannot reject a valid feed; it is cut to 64 characters
>   (visible in the unknown-version `bozo_exception`).
>
> Truncation counts characters rather than bytes ([[text-processing/spec]] FR-006).
>
> **Priority**: must

## MODIFIED

### FR-007

Old:

> ### FR-007
>
> WHEN a scope exceeds `max_json_extensions`, or a value's serialized size exceeds
> `max_text_length`, THE SYSTEM SHALL drop the excess key or value without setting `bozo`.
>
> **Priority**: must

New:

> ### FR-007
>
> WHEN capturing extensions THE SYSTEM SHALL apply these bounds while the document streams, without
> setting `bozo`:
>
> - A scope keeps at most `max_json_extensions` values; past the cap the alphabetically first keys
>   survive.
> - A value is dropped when its compact serialization exceeds `max_text_length` bytes.
> - A value is dropped when it has more than `max(1024, max_text_length / size_of::<Value>())` nodes
>   (every scalar, array and object; object keys are not counted), `Value` being `serde_json::Value`.
>   With default limits this is 327680 nodes on 64-bit targets.
> - A key longer than `max_text_length` bytes drops the extension.
> - A value is not built past either bound; the rest of it is still validated (FR-011).
> - For duplicate keys the last occurrence wins, so a later over-bound value removes the key. A key
>   that the count cap rejected or evicted earlier is not restored in that case, so a scope may then
>   hold fewer than `max_json_extensions` values. Every occurrence of a duplicate nested key counts
>   against the size and node bounds.
>
> **Priority**: must

### NFR-PERF-001

Old:

> ### NFR-PERF-001
>
> Unread and mistyped members are not materialized, so they add no memory proportional to their
> size. Extension values are the exception (#606).

New:

> ### NFR-PERF-001
>
> Unread and mistyped members and dropped extension values are not materialized, so they add no
> memory proportional to their size. Values that are kept are bounded one by one (FR-007), with no
> per-document budget (#617).

### Edge cases (6), nesting

Old:

> | Nesting inside a value | Bounded by `serde_json`'s recursion limit during deserialization |

New:

> | Nesting inside a value | Bounded by `serde_json`'s recursion limit during deserialization |
> | Dense value within the size bound but over the node bound | Dropped, no `bozo` (FR-007) |
> | `id` or `url` over `max_text_length` | Field absent, item kept (FR-012) |

### Edge cases (6), nested scopes

Old:

> (known limitation, `TODO(critic)` in `parser/json.rs`)

New:

> (known limitation, #623)

### SC-002

Old:

> `test_acceptance_inheritance_bounds.rs` | pass |

New:

> `test_acceptance_inheritance_bounds.rs`, `test_json_extension_memory.rs` | pass |

### Former draft note

Old:

> values are excluded, not truncated. The draft excluded

New:

> values are excluded, not truncated (a node bound was added by #606). The draft excluded

## REMOVED

- Known discrepancies for #606 and #607.

## Deviations

- FR-007: a per-value node cap drops values that fit the serialized size bound (breaking; approved by the user).
- FR-007: with duplicate keys, a rejected or evicted key is not restored, so fewer than `max_json_extensions` values may be returned without `bozo` (approved by the user).
- FR-012: free text is truncated while identifiers, URLs, dates, types and language tags are dropped.
