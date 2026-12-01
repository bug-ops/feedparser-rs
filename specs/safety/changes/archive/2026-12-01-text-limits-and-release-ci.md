---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: text-limits-and-release-ci (safety)

> [!info]
> Merged into the spec. Change set: #600, #606, #607.

## ADDED

**FR-011**

> ### FR-011
>
> WHEN a limit applies inside a single value THE SYSTEM SHALL enforce it without failing the parse:
> JSON Feed strings by `max_text_length` ([[json-feed/spec]] FR-012); JSON Feed extension values by
> serialized size and node count ([[json-feed/spec]] FR-007); markup inside an XML text element by
> `max_nesting_depth`, with `bozo` ([[core-parsing/spec]] FR-021).
>
> **Priority**: must

## MODIFIED

### Success Criteria

Old:

> `test_itunes_category_limit.rs`, `test_element_lang_cap.rs` and

New:

> `test_itunes_category_limit.rs`, `test_element_lang_cap.rs`, `test_json_extension_memory.rs`,
> `test_nested_text_and_empty_values.rs` and

## REMOVED

- Open limitation for #606 and #607.

## Deviations

- See the deviations of the [[json-feed/spec]] and [[core-parsing/spec]] deltas of the same name.
