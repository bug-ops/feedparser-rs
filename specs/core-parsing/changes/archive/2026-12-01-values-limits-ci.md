---
tags:
  - sdd
  - delta
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: values-limits-ci (core-parsing)

> [!info]
> Merged into the spec. Change set: #617, #618, #619, #620, #625, #626.

## MODIFIED

- FR-019: adds rows for the Atom feed (`title`, `subtitle`, `rights`, `generator`, dates, `id`, `icon`, `logo`), the RSS 1.0 channel, RSS 2.0 channel `ttl`, `docs` and licence, item `itunes:explicit`, iTunes values that create no `entry.itunes`, and Dublin Core handlers that ignore empty text (#619).
- FR-022: content around the `div` wrapper is kept with `bozo`; whitespace, comments, whitespace character references and whitespace-only CDATA around it stay clean; XML errors inside the construct always set `bozo` (#620).
- Edge cases, SC-003 and Known Discrepancies updated; T032 and T033 ticked.

## Deviations

- #619 scope extended, approved by the user, to Atom feed `icon`, `logo`, `generator`, dates, `subtitle`, `rights` and the RSS 1.0 channel `link`.
- Python feedparser lets most empty elements win; the empty-element rules deliberately differ.
- An RSS item whose only iTunes value is empty now has no `itunes` object instead of an all-empty one.
- Residual empty-element cases (feed-level iTunes text, Media RSS `title` and `description`, summary-from-content fallback, `managingEditor`, `webMaster`, Atom `source` children) stay open (#639).
- CDATA inside an xhtml construct and self-closed non-void elements in it stay open (#640).
