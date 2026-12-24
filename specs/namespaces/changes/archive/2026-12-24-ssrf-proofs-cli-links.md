---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: ssrf-proofs-cli-links (namespaces)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## MODIFIED

### FR-010

Old:

~~~text
WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve RSS 1.0 links against `xml:base`
(#714).

**Priority**: should
~~~

New:

~~~text
WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve RSS 1.0 links, a relative channel
`link` included, against `xml:base` or else the document base ([[text-processing/spec]] FR-005)
(#714, #760).

**Priority**: should
~~~
