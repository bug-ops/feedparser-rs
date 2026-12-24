---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: backlog-batch (text-processing)

> [!info]
> Merged into the spec. Change set: #705, #740.

## MODIFIED

### FR-003

Old:

~~~text
relaxed weekday; year only; year-month; asctime; the format list in `util/date.rs` (ISO, W3C,
RFC 822, US and European forms).
~~~

New:

~~~text
relaxed weekday; year only; year-month; ISO 8601 basic (`YYYYMMDD`) and ordinal (`YYYY-DDD`) dates
with a year of 1000 or later; asctime; the format list in `util/date.rs` (ISO, W3C,
RFC 822, US and European forms). The month abbreviation `Sept` is read as `Sep` (#705). ISO 8601
week dates are not parsed.
~~~

### Section 9

Old:

~~~text
- Basic ISO 8601, ordinal, week and `Sept` date forms are not parsed (#705).
~~~

New:

~~~text
- ISO 8601 week dates (`YYYY-Www-D`) are not parsed; Python feedparser misreads them (assumption, #705).
~~~

## Deviations

- Week dates, listed in #705, are left unparsed. Tests for the date mutation survivors of #740 were added with no behaviour change.
