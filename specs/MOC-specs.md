---
aliases:
  - Specifications Index
tags:
  - moc
  - sdd
created: 2026-12-01
status: moc
---

# Specifications

> [!abstract]
> Index of the `feedparser-rs` specifications. They describe the behaviour of the code at
> release v0.8.0 (branch `release/v0.8.0`, changes since v0.7.2 up to #676) with the
> `harden-decoding-and-lints`, `feed-correctness-and-limits`, `feed-text-and-language-fixes`,
> `text-limits-and-release-ci`, `values-limits-ci`, `parity-fetch-errors-and-packaging`, `npm-glibc-floor-and-parser-fixes` `rss10-bozo-itunes-parity`, `parser-recovery-json-bindings`, `parser-recovery-json-python`,
> `plain-text-parity` and `parser-parity-ci-mise` (unreleased) changes applied. Where a spec and the code disagree,
> the code wins and the discrepancy is recorded in the spec. Packages under
> "Planned capabilities" are the exception: they describe code that does not exist yet.

## Foundation

- [[constitution]] — architecture, stack and non-negotiable rules

## Capabilities

| Capability | Spec | Plan | Tasks | Open issues |
|------------|------|------|-------|-------------|
| Entry points, format detection, RSS/Atom parsing, bozo | [[core-parsing/spec\|spec]] | [[core-parsing/plan\|plan]] | [[core-parsing/tasks\|tasks]] | #686 |
| JSON Feed and extension objects | [[json-feed/spec\|spec]] | [[json-feed/plan\|plan]] | [[json-feed/tasks\|tasks]] | none |
| XML namespace extensions | [[namespaces/spec\|spec]] | [[namespaces/plan\|plan]] | [[namespaces/tasks\|tasks]] | #741 |
| iTunes and Podcast 2.0 | [[podcast/spec\|spec]] | [[podcast/plan\|plan]] | [[podcast/tasks\|tasks]] | none |
| Encoding, dates, text and URL resolution | [[text-processing/spec\|spec]] | [[text-processing/plan\|plan]] | [[text-processing/tasks\|tasks]] | #705, #739, #740 |
| HTML sanitization, parser limits, URL safety | [[safety/spec\|spec]] | [[safety/plan\|plan]] | [[safety/tasks\|tasks]] | #720, #721, #722, #727, #728, #739, #740 |
| HTTP fetching | [[http-fetching/spec\|spec]] | [[http-fetching/plan\|plan]] | [[http-fetching/tasks\|tasks]] | #692 |
| Python bindings | [[python-bindings/spec\|spec]] | [[python-bindings/plan\|plan]] | [[python-bindings/tasks\|tasks]] | #690 |
| Node.js bindings | [[node-bindings/spec\|spec]] | [[node-bindings/plan\|plan]] | [[node-bindings/tasks\|tasks]] | #745 |
| CI and developer tooling | [[ci-tooling/spec\|spec]] | [[ci-tooling/plan\|plan]] | [[ci-tooling/tasks\|tasks]] | #743, #744, #745 |

## Planned capabilities

Not implemented: these packages describe target behaviour, not the code.

| Capability | Spec | Plan | Tasks | Status | Open issues |
|------------|------|------|-------|--------|-------------|
| Command line tool `fprs` and agent skill | [[cli/spec\|spec]] | [[cli/plan\|plan]] | [[cli/tasks\|tasks]] | planned, no task started | #759 |

Project-wide open issues: #692 (post-quantum risk), #711 (fuzz seed corpora), #713 (Dependabot
auto-merge).

## Maintenance

- Specifications live only in this `specs/` folder.
- Only the `sdd` agent (`sdd-orchestrator`) edits them.
- A change that creates or alters functionality updates the matching specification in the same PR.
- A change to an existing capability is written as `specs/<capability>/changes/<change-slug>.md`
  (ADDED / MODIFIED / REMOVED by requirement id), merged into `spec.md` before the PR merges and
  moved to `changes/archive/`.
- A new capability gets its own folder with `spec.md`, `plan.md`, `tasks.md` and a row above.
- A task is ticked only when verified in the code.

## History

Three drafts written before this set were folded into it:

| Former draft | Shipped by | Now in |
|--------------|-----------|--------|
| 001 podcast chat, podping, valueTimeSplit | #437, #466, #467, #480 | [[podcast/spec]] |
| 002 `ParseOptions.sanitize_html` not wired | #438 | [[safety/spec]] |
| 003 JSON Feed extension objects | #487 | [[json-feed/spec]] |
