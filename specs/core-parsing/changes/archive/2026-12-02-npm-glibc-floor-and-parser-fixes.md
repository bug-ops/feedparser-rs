---
tags:
  - sdd
  - delta
created: 2026-12-02
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: npm-glibc-floor-and-parser-fixes (core-parsing)

> [!info]
> Merged into the spec. Change set: #589, #608, #612, #624, #638, #643.

## MODIFIED

- FR-002: `<rss version="0.90">` and a versionless `<rss>` report `rss` (`RssUnknown`); `rss090` only for Netscape RDF. Old rows: `0.90` gave `rss090`, no version gave `rss20` (#589).
- FR-020: adds the RSS 1.0 channel fallback to the `rdf:RDF` root `xml:lang` (#612).
- FR-021: the event loop is the single place that decrements nesting depth after a child (#608; the double decrement was observable only in RSS 2.0, Atom and RSS 1.0 only had their code paths unified).
- FR-022: xhtml applies `max_nesting_depth` and `max_text_length` while reading, `bozo` on truncation (#643).
- Known Discrepancies: #589, #612, #608 and #624 entries removed; RSS 1.0 nesting `Err` follow-up added.
- Tasks T029, T030, T035 ticked; T040, T041 added.

## REMOVED

- Public `ParsedFeed::check_entry_limit`, trait `XmlEvents`, `parser/namespace_detection.rs`, `new_event_buffer` and `new_text_buffer` removed; `skip_element` takes `&mut XmlReader` (#624, #638).
- Breaking: the `rss` version string for `0.90` and versionless roots (#589).

## Deviations

- #612 deliberately deviates from Python feedparser 6.0.14, which ignores the root `xml:lang` for RSS 1.0 and keeps an empty `dc:language` as `""`.
