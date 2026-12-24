---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: ssrf-proofs-cli-links (ci-tooling)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## ADDED

### FR-010

WHEN a change touches `formal/**`, the classifier or the resolver THE SYSTEM SHALL build the Lean
proofs, verify them with the gate in a separate job and compare the Rust code with the oracle, all
three part of `ci-success`. The gate scripts are not vendored: `formal/fetch-gate.sh` fetches them at
a pinned commit. `formal.yml` runs the long differential run, all of IPv4, the L3 refinement and the
IANA registry diff, nightly and by hand; its L3 jobs also run on pull requests that touch what they
check, outside `ci-success` (#748).

**Priority**: must
