---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: npm-glibc-floor-and-parser-fixes (http-fetching)

> [!info]
> Merged into the spec. Change set: #569, #645.

## MODIFIED

- FR-006: user agent cap is 512 bytes cut at a character boundary, was 512 characters (#645).
- Known Discrepancies: `parse_url` example entry removed; T007 added (#569).
