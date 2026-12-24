---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: automerge-commit-checks (ci-tooling)

> [!info]
> Merged into the spec.

## MODIFIED

### FR-008

Old:

~~~text
WHEN the auto-merge workflow runs THE SYSTEM SHALL enable auto-merge only if the pull request author
is `dependabot[bot]`, the head repository is this repository and the triggering actor is
`dependabot[bot]` (#713).

**Priority**: must
~~~

New:

~~~text
WHEN the auto-merge workflow runs for a patch or minor update THE SYSTEM SHALL enable auto-merge only
if the pull request author is `dependabot[bot]`, the head repository is this repository, the
triggering actor is `dependabot[bot]` (#713), every commit of the pull request has author
`dependabot[bot]`, committer `web-flow` and a verified signature, and the last listed commit is the
head commit of the event. The merge request SHALL be pinned to that head commit
(`--match-head-commit`). If a commit check fails, or the commits cannot be listed, the job SHALL fail
without enabling auto-merge.

WHEN an actor other than `dependabot[bot]` pushes to a Dependabot pull request whose head repository
is this repository THE SYSTEM SHALL disable auto-merge if it is enabled.

**Priority**: must
~~~

### Section 6

Added rows: a person rewriting a Dependabot branch; a failed or late disable job.

### Section 9

Added item: the workflow does not start while `pull_request_target` is blocked.
