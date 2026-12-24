---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: open-issue-batch (namespaces)

> [!info]
> Merged into the spec. Change set: #801.

## MODIFIED

### FR-015

Old:

~~~text
### FR-015

WHEN a `cc:license` or `creativeCommons:license` element gives a URL with an acceptable scheme
([[safety/spec]] FR-009) THE SYSTEM SHALL set `license` from it, at feed and at entry level,
independently of the `rel="license"` link, which a full link collection drops. An unacceptable URL
neither sets nor overwrites `license` (#723).

**Priority**: must
~~~

New:

~~~text
### FR-015

WHEN a `cc:license` or `creativeCommons:license` element gives a URL with an acceptable scheme
([[safety/spec]] FR-009) THE SYSTEM SHALL set `license` from it, at feed and at entry level,
independently of the `rel="license"` link, which a full link collection drops. An unacceptable URL
neither sets nor overwrites `license` (#723). An `rdf:resource` of only whitespace is ignored, so
the element text still gives the URL, and a blank value never replaces a good `license` or
`wfw:commentRss` ([[safety/spec]] FR-009, #801).

**Priority**: must
~~~
