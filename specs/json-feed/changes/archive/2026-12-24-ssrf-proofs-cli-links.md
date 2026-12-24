---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[json-feed/spec]]"
---

# Delta: ssrf-proofs-cli-links (json-feed)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## ADDED

### FR-018

WHEN a fetched JSON Feed is parsed with `resolve_relative_uris` true THE SYSTEM SHALL resolve its
relative URLs against the document base as [[text-processing/spec]] FR-005 describes (#760). Input
without a document base keeps them as written.

**Priority**: must

## MODIFIED

### Out of Scope

Old:

~~~text
Interpreting any specific extension; relative URL resolution (`resolve_relative_uris` is
ignored because JSON Feed has no base mechanism); serialization.
~~~

New:

~~~text
Interpreting any specific extension; a base declared inside the document (JSON Feed has none);
serialization.
~~~
