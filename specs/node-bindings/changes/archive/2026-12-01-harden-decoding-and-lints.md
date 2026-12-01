---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[node-bindings/spec]]"
---

# Delta: harden-decoding-and-lints (node-bindings)

> [!info]
> Merged into the spec. Change set: #528, #529, #535, #540 to #549 and #555.

## ADDED

None.

## MODIFIED

### Edge Cases

Old:

> | URL string passed to `parse` | Treated as feed content |

New:

> | URL string passed to `parse` | Treated as feed content |
> | `string` content whose XML declaration names another encoding | Its UTF-8 bytes are decoded again: possible mojibake, or correct text with `bozo=true` (#564) |

### Success Criteria

Old:

> `node --test` suites in `__test__/` pass in CI.

New:

> `node --test` suites in `__test__/` pass in CI; the crate's Rust unit tests also run in the
> Ubuntu, Node.js 22 leg of `test-node`, including on Node-only pull requests.

### Known Discrepancies

Old:

> - The Node.js tests were not run while writing this spec.

New:

> - `string` input is re-decoded using the XML declaration (#564).
> - The crate does not compile with `--no-default-features` (#568).

### Known Discrepancies: resolved item

Old:

> - #546.

New:

> (removed)

## REMOVED

None.

## Deviations

- The four `needless_pass_by_value` suppressions on exported functions stay
  `#[allow(.., reason = "..")]`: `#[napi]` copies the attribute onto generated code, where an
  `expect` is never fulfilled.
