---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: unclosed-text-urls-batch (ci-tooling)

> [!info]
> Merged into the spec. Change set: #765, #766, #770, #772, #773.

## ADDED

### FR-011

WHEN the Rust doctests run THE SYSTEM SHALL also run those of the core crate with
`--no-default-features` (mise `test:doc`), so an example that needs `http` is gated on it (#773).

**Priority**: must

### FR-012

WHEN a test asserts linear running time THE SYSTEM SHALL use the shared
`tests/common/linear.rs`, which measures thread CPU time on unix (`rustix`, wall clock elsewhere) and
passes if any of a few attempts is within the bound (#766).

**Priority**: should

### FR-013

The `run` scripts of `ci.yml` SHALL NOT expand `${{ }}` expressions; values reach them through
`env` (#765).

**Priority**: must

### FR-014

WHEN the L3 refinement is checked THE SYSTEM SHALL document that the downloaded Mathlib `.olean`
cache is trusted without replay and that the L2 proofs do not use Mathlib
(`formal/Extracted/scripts/check-axioms.sh`, `CONTRIBUTING.md`) (#770). The scheduled all-of-IPv4
job SHALL time out after 20 minutes, twice the one measured duration (#772).

**Priority**: should

## MODIFIED

### Section 9

Old:

~~~text
- `ci.yml` expands an expression inside a `run` script (#765).
~~~

New:

~~~text
- Some tests outside `tests/common/linear.rs` keep absolute wall-clock bounds (#783).
~~~
