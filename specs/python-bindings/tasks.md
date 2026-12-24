---
aliases:
  - Python Bindings Tasks
tags:
  - sdd
  - tasks
  - python
created: 2026-12-01
status: permanent
related:
  - "[[python-bindings/spec]]"
  - "[[python-bindings/plan]]"
---

# Tasks: Python Bindings

## Implemented

- [x] T001: Parse functions, limits and error mapping (FR-001 to FR-003, FR-006)
- [x] T002: Dict and attribute access with aliases, dates (FR-004, FR-005)
- [x] T003: Podcast and `json_extensions` exposure (FR-007) (#467, #480, #487)
- [x] T004: Inherit workspace lints and lint in CI (NFR-MNT-001) (#543)
- [x] T005: Split `__getitem__` dispatch (FR-004) (#545)
- [x] T006: Drop deprecated maturin feature (NFR-POR-001) (#548)
- [x] T007: Add the Python 3.14 classifier (NFR-POR-001) (#549)
- [x] T008: Do not re-decode `str` input (FR-002) (#564)
- [x] T010: Check the source size before copying (FR-008) (#577)
- [x] T011: Release the GIL around core calls (FR-009) (#630)
- [x] T012: Full keyword-only `ParserLimits` (FR-003) (#633)
- [x] T013: `FetchError` hierarchy (FR-006) (#634)
- [x] T014: `entry.image` (FR-010) (#635)

- [x] T009: Build without the `http` feature (#565)
- [x] T015: Shared `geo_location_to_py_dict`; `doc = false` on the py lib (#566, #570)
- [x] T016: `json_extensions` on `Person`, `Link`, `Enclosure` (FR-007) (#659)
- [x] T017: Support Python 3.11 to 3.15 with `abi3-py311` wheels (NFR-POR-001) (#678, #679)
- [x] T018: One `json_extensions` dict per object (FR-007) (#674)

## Plain-text parity

- [x] T019: Mapping protocol (FR-012) (#695)
- [x] T020: Pickle and copy (FR-013) (#707)
- [x] T021: File-like input (FR-011) (#708)
- [x] T022: Free-threaded support and wheels (FR-014, NFR-POR-001) (#691)
- [x] T023: Differential test against Python feedparser (FR-015) (#715)

## Parser parity

- [x] T024: Pickle and copy nested result objects (FR-013) (#725, #742)

## Backlog batch

- [x] T025: Build child objects once per parent (FR-016) (#690)

## Cached children

- [x] T026: Cache the remaining child objects and add `__copy__` (FR-016) (#764)

## Image keys and shallow copies

- [x] T027: `copy.copy` of `Link`, `Person` and `Enclosure` shares `json_extensions` (FR-007) (#781)
- [x] T028: `links` key of an image (FR-010) (#782)

## See Also

- [[MOC-specs]]
