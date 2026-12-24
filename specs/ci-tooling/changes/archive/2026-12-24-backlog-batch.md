---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: backlog-batch (ci-tooling)

> [!info]
> Merged into the spec. Change set: #713, #743, #744, #745.

## ADDED

### FR-008

WHEN the auto-merge workflow runs THE SYSTEM SHALL enable auto-merge only if the pull request author
is `dependabot[bot]`, the head repository is this repository and the triggering actor is
`dependabot[bot]` (#713).

**Priority**: must

### FR-009

The repository SHALL ignore build and coverage task outputs and secret-shaped files (#743); the
binding READMEs SHALL describe development through the mise tasks (#744); `lint:node` SHALL report
no warning, with `biome.json` matching the locked biome version (#745).

**Priority**: should

## REMOVED

- Section 9 items on #743, #744 and #745.

## Deviations

- #713: the actor condition is kept next to the author and head repository checks (approved by the user), so a static analyser still reports it.
