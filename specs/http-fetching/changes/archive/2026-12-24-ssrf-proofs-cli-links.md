---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: ssrf-proofs-cli-links (http-fetching)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## ADDED

### FR-009

WHEN `parse_url*` receives a feed THE SYSTEM SHALL give the parser a document base for relative links
([[text-processing/spec]] FR-005): `Content-Location` resolved against the final URL when the result
is a safe http(s) URL, else the final URL when safe, else none. A base over 512 bytes is retried
without its query and fragment, else not used; an unusable or over-long `Content-Location` falls back
to the final URL (#760).

**Priority**: must
