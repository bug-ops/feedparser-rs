---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Delta: harden-decoding-and-lints (python-bindings)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

**NFR-MNT-001, NFR-POR-001**

> ### NFR-MNT-001
>
> The crate inherits the workspace lints and is linted by workspace clippy in CI; its suppressions
> are `#[expect(.., reason = "..")]`.
>
> ### NFR-POR-001
>
> Package classifiers list Python 3.10 to 3.14. The maturin configuration does not enable the
> deprecated PyO3 `extension-module` feature (maturin sets the environment variable itself).

## MODIFIED

### FR-004

Old:

> aliases of `types/compat.rs` (for example `channel`, `items`, `guid`, `description`, `modified`,
> `date`).

New:

> aliases of `types/compat.rs` (for example `channel`, `items`, `guid`, `description`, `modified`,
> `date`). Entry and feed field names are parsed into the closed `EntryKey` / `FeedKey` enums
> (`types/keys.rs`), which also give the `keys()` order and the alias targets.

### Edge Cases

Old:

> | String that looks like a URL | Fetched, never parsed as content |

New:

> | String that looks like a URL | Fetched, never parsed as content |
> | `str` content whose XML declaration names another encoding | Its UTF-8 bytes are decoded again: possible mojibake, or correct text with `bozo=true` (#564) |

### Known Discrepancies

Old:

> - The Python test suite was not run while writing this spec.
> - #543, #545, #548, #549.

New:

> - `str` input is re-decoded using the XML declaration (#564).
> - The crate does not build without the `http` feature (#565).
> - `geo_location_to_py_dict` is duplicated (#566).
> - The library name collides with the core crate in workspace documentation (#570).
> - Release wheels built without `extension-module` were checked on macOS only; the release
>   workflow builds the manylinux and Windows wheels without testing them.

## REMOVED

None.

## Deviations

- A conversion error on an alias target now propagates instead of being swallowed before the
  next target is tried.
