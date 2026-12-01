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
> commit `460bf69` (v0.7.2 plus the unreleased changes) with the
> `harden-decoding-and-lints` change applied. Where a spec and the code disagree,
> the code wins and the discrepancy is recorded in the spec.

## Foundation

- [[constitution]] — architecture, stack and non-negotiable rules

## Capabilities

| Capability | Spec | Plan | Tasks | Open issues |
|------------|------|------|-------|-------------|
| Entry points, format detection, RSS/Atom parsing, bozo | [[core-parsing/spec\|spec]] | [[core-parsing/plan\|plan]] | [[core-parsing/tasks\|tasks]] | #551, #558, #562, #574, #577 |
| JSON Feed and extension objects | [[json-feed/spec\|spec]] | [[json-feed/plan\|plan]] | [[json-feed/tasks\|tasks]] | #552, #554, #563 |
| XML namespace extensions | [[namespaces/spec\|spec]] | [[namespaces/plan\|plan]] | [[namespaces/tasks\|tasks]] | #554, #572 |
| iTunes and Podcast 2.0 | [[podcast/spec\|spec]] | [[podcast/plan\|plan]] | [[podcast/tasks\|tasks]] | #557 |
| Encoding, dates, text and URL resolution | [[text-processing/spec\|spec]] | [[text-processing/plan\|plan]] | [[text-processing/tasks\|tasks]] | #556, #563 |
| HTML sanitization, parser limits, URL safety | [[safety/spec\|spec]] | [[safety/plan\|plan]] | [[safety/tasks\|tasks]] | #554, #571, #576, #577, #578 |
| HTTP fetching | [[http-fetching/spec\|spec]] | [[http-fetching/plan\|plan]] | [[http-fetching/tasks\|tasks]] | #553, #569 |
| Python bindings | [[python-bindings/spec\|spec]] | [[python-bindings/plan\|plan]] | [[python-bindings/tasks\|tasks]] | #564, #565, #566, #570 |
| Node.js bindings | [[node-bindings/spec\|spec]] | [[node-bindings/plan\|plan]] | [[node-bindings/tasks\|tasks]] | #553, #564, #568 |

Project-wide open issues: #559 (instructions and crate docs disagree with the code); #561, #567,
#573, #575 (CI and tooling, see [[constitution]]).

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
