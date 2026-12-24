---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[ci-tooling/spec]]"
---

# Delta: parser-sanitizer-batch (ci-tooling)

> [!info]
> Merged into the spec.

## ADDED

### FR-015

WHEN a pull request from a branch of this repository is opened, updated or reopened THE SYSTEM SHALL
label it with `labeler.yml`, triggered by `pull_request` (#795). Fork pull requests are skipped, not
failed, since their token is read-only. The workflow file comes from the pull request's merge commit,
so a Dependabot bump of an action used there runs the new version with `pull-requests: write` before
review.

**Priority**: should

## MODIFIED

### Edge cases

Old:

~~~text
| The job that disables auto-merge fails or starts late | Best effort: it is not a required check |
~~~

New:

~~~text
| The job that disables auto-merge fails or starts late | Best effort: it is not a required check |
| Pull request from a fork | The labeler job is skipped; the pull request stays unlabelled (FR-015) |
~~~

### Section 9 (auto-merge trigger)

Old:

~~~text
  policy blocks `pull_request_target`, so FR-008 is not in effect until the trigger is allowed or the
  workflow is redesigned.
~~~

New:

~~~text
  policy blocks `pull_request_target`, so FR-008 is not in effect until the trigger is allowed or the
  workflow is redesigned. `dependabot-automerge.yml` keeps that trigger (only the labeler moved,
  FR-015), so the maintainer has to allow it in the repository's Actions policy (#806).
~~~

## Deviations

- Only `labeler.yml` moved to `pull_request`; the auto-merge part of #795 is #806.
