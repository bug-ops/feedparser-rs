---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: values-limits-ci (safety)

> [!info]
> Merged into the spec. Change set: #617, #618, #619, #620, #625, #626.

## MODIFIED

- FR-006: limits table gains `max_json_extension_memory_bytes`; truncation by `max_text_length` and `max_attribute_length` counts bytes (#617, #618).
- FR-011 names the memory budget. Constitution: `persist-credentials: false` on every checkout and no dependency install in the npm publish job (#625, #626).
- T013 and T014 ticked.
