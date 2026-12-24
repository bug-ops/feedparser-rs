---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: ssrf-proofs-cli-links (text-processing)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## MODIFIED

### FR-005

Old:

~~~text
WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against `xml:base`
(Atom, RSS 1.0) or the channel `link` (RSS 2.0). JSON Feed is not resolved.

A base whose resolved value is longer than 512 bytes is not adopted: the previous base stays in
effect, both for resolution and in `TextConstruct.base` and `Content.base`, and relative URLs stay
unresolved when there is none. `BaseUrlContext::update_base` and `child_with_base` behave the same
way. `feed.link` keeps the full channel link.

**Priority**: must
~~~

New:

~~~text
WHEN `resolve_relative_uris` is true THE SYSTEM SHALL resolve relative links against the base in
effect, per format:

| Format | Initial base | Declared base | What is resolved |
|--------|--------------|---------------|------------------|
| RSS 2.0 | Document base, else the channel `link` | `xml:base` on `rss`, `channel`, `item`, also for byte input | Links, the channel `link` included; a channel `atom:link` stores the resolved `href` (`next_url` too) |
| RSS 1.0 | Document base | `xml:base` | Links, a relative channel `link` included |
| Atom | Document base | `xml:base` | Links |
| JSON Feed | Document base | none | Feed link, `icon`, `logo`, `next_url`, links and author `uri` and avatar; entry link, `external_url`, links, image, enclosures and authors; sets `content[].base` |

The document base exists only for fetched feeds ([[http-fetching/spec]] FR-009). It replaces the
channel `link` as the base, as in Python `feedparser`. A relative `xml:base` that stays relative is
ignored. JSON Feed joins only non-empty relative references, keeps absolute ones as written, and
resolves authors before entries inherit them.

A base is adopted only when its resolved value is a safe http(s) URL of at most 512 bytes: otherwise
the previous base stays in effect, both for resolution and in `TextConstruct.base` and
`Content.base`, and relative URLs stay unresolved when there is none. `BaseUrlContext::update_base`
and `child_with_base` behave the same way, so input without a document base does not report a
relative or unsafe `xml:base` in `*_detail.base`.

WHEN `resolve_relative_uris` is false THE SYSTEM SHALL keep references as written.

**Priority**: must
~~~

## Deviations

- JSON Feed authors are resolved before entries inherit them, not after as planned, so the inherited-author cap counts resolved bytes ([[safety/spec]] FR-010).
