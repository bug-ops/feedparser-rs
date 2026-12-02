---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: parser-recovery-json-bindings (json-feed)

> [!info]
> Merged into the spec. Change set: #662, #663, #664, #665, #659.

## ADDED

- FR-014: item `id` typing (string kept; i64, u64, finite f64 stringified; null and over-long read as absent without `bozo`; bool, array, object and lossy numbers give `bozo` and `None`) (#665).
- FR-015: truncated or corrupted JSON keeps metadata and leading items, `bozo` last, version `Unknown` if unread, limits apply (#664).
- FR-003 references FR-014; FR-013 capture is exposed in bindings (#659). Tasks T014 to T016.

## Deviations

- `null` and over-long `id` read as absent without `bozo`: approved by the user via team-lead.
- Integral float ids at or above 2^53 (such as `1e22`) are mistyped: approved by the user via team-lead.
