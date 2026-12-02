---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: parser-recovery-json-bindings (core-parsing)

> [!info]
> Merged into the spec. Change set: #662, #663, #664, #665, #659.

## ADDED

- FR-006 (extension): bare `&` in RSS 2.0, RSS 1.0 and Atom text is kept (`&amp;` after sanitize), titles kept, `Defect::BareAmpersand` sets `bozo`; CDATA and comments untouched (#662).
- FR-023 (extension): reader recreated from the next `<` once per `SyntaxError` kind; second pass with implied end tags before the exact item or entry name only after a resync and only if strictly more entries; no implied close for items nested below an item; `parse_text_input` counts nested `<textInput>` (#663).
- Edge-case rows and SC-003 test files added. Tasks T044, T045.

## Deviations

- Nested `<textInput>` fix and the nested-item guard were added at the lead's request, approved by the user via team-lead.
