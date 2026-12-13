---
aliases:
  - Node.js Bindings Tasks
tags:
  - sdd
  - tasks
  - node
created: 2026-12-01
status: permanent
related:
  - "[[node-bindings/spec]]"
  - "[[node-bindings/plan]]"
---

# Tasks: Node.js Bindings

## Implemented

- [x] T001: Parse functions, options, errors (FR-001 to FR-004, FR-006)
- [x] T002: Type mirrors and dates (FR-005)
- [x] T003: Podcast and `json_extensions` exposure (FR-007) (#467, #480, #487)
- [x] T004: Run node crate Rust tests on node-only PRs (#546)
- [x] T005: Bound downloads in `parseUrl*` (FR-004) (#553)
- [x] T006: Do not re-decode `string` input (FR-002) (#564)
- [x] T007: Single npm package with five binaries, pack and clean-install gate (NFR-POR-001) (#628)
- [x] T008: Release publish fails on `npm publish` errors (NFR-POR-001) (#629)
- [x] T009: Expose `ParseOptions.limits`, remove `maxSize` (FR-003, FR-004) (#633)
- [x] T010: Typed fetch rejections (FR-006) (#634)
- [x] T011: Promise-returning `parseUrl*` (FR-008) (#636)
- [x] T012: `Entry.image` (FR-009) (#635)
- [x] T013: Linux gnu binaries built for glibc 2.17 with a release gate (NFR-POR-001) (#648)
- [x] T014: Build without the `http` feature; `index.d.ts` limit docs without snake_case names (#568, #646)
- [x] T015: `jsonExtensions` on `Person`, `Link`, `Enclosure` (FR-007) (#659)

## Plain-text parity

- [x] T016: Remove the `#[allow]` attributes; generated bindings unchanged (NFR-MNT-001) (#712)

## See Also

- [[MOC-specs]]
