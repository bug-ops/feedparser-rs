---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[node-bindings/spec]]"
---

# Delta: npm-glibc-floor-and-parser-fixes (node-bindings)

> [!info]
> Merged into the spec. Change set: #568, #646, #648, #596.

## MODIFIED

- NFR-POR-001: Linux gnu binaries target glibc 2.17 (`--use-napi-cross`, sha512-pinned `@napi-rs/cross-toolchain` 1.0.5, release gate); measured aarch64 2.17, x86_64 2.16 (#648).
- `ParserLimits` exposes `maxGeoPoints` (#596).
- Known Discrepancies: #568 and the `index.d.ts` limit-docs entries removed; T013, T014 added.
