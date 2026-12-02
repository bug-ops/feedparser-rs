---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: parser-recovery-json-bindings (python-bindings)

> [!info]
> Merged into the spec. Change set: #662, #663, #664, #665, #659.

## MODIFIED

- FR-007: `json_extensions` also on `Person`, `Link`, `Enclosure`; their `keys()` always lists `json_extensions` last; `values()` and `items()` return Python objects (#659). Old: only feed and entry.
- Task T016 ticked.
