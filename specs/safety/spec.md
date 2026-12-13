---
aliases:
  - Sanitization Limits and URL Safety
  - ParseOptions sanitize_html
tags:
  - sdd
  - spec
  - security
  - sanitization
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: HTML Sanitization, Parser Limits and URL Safety

## 1. Overview

Protect consumers from hostile feed content: script injection, resource exhaustion and unsafe
URLs.

### Out of Scope

Custom sanitizer allow-lists; protection of consumers that disable sanitization.

## 2. User Stories

### US-001: Safe by default

AS A feed reader developer I WANT HTML sanitized by default SO THAT rendering summaries does not
execute feed scripts.

```
GIVEN content with a script tag and an onerror attribute
WHEN parsed with default options
THEN neither appears in the output
```

### US-002: Opt out and tune

AS A developer with trusted feeds I WANT to disable sanitization or change limits.

## 3. Functional Requirements

### FR-001

WHEN `sanitize_html` is true (default, `strict()`) THE SYSTEM SHALL sanitize, for every format:
feed `title`, `subtitle`, `summary`, `rights`, `dc_rights`, image and textinput title and
description, iTunes subtitle and summary; entry `title`, `subtitle`, `summary`, `rights`,
`dc_rights`, `media_title`, `media_description`, `content`, source title and rights, iTunes
title, subtitle and summary.

The sanitizer is the only trust boundary for feed markup: a value that holds child markup
([[core-parsing/spec]] FR-021) is never typed as plain text, so it cannot bypass sanitization.

**Priority**: must

### FR-002

WHEN a text construct is typed plain text and the flat field equals its value, or content is
`text/plain`, THE SYSTEM SHALL leave it unchanged. A flat value that differs from its plain-text detail
is sanitized.

**Priority**: must

### FR-003

WHEN `sanitize_html` is false THE SYSTEM SHALL keep values verbatim.

**Priority**: must

### FR-004

WHEN sanitizing THE SYSTEM SHALL keep only the allow-listed tags (`SAFE_TAGS`) and attributes
`alt, cite, class, href, id, src, title`, allow URL schemes `http`, `https`, `mailto`, and add
`rel="nofollow noopener noreferrer"` to links.

**Priority**: must

### FR-005

WHEN markup nests deeper than `max_html_nesting_depth` or has more than 10000 tags in a field
THE SYSTEM SHALL escape the whole field as plain text instead of parsing it.

**Priority**: must

### FR-006

WHEN parsing THE SYSTEM SHALL apply the `ParserLimits` profile selected (table below).
Collections over a limit are truncated without `bozo`; entry and size overflow behave as in
[[core-parsing/spec]]. Namespace handlers and the JSON Feed parser apply the per-collection limit
(`dc_subject`, `itunes.categories` and `itunes.keywords` use `max_tags`; Atom `source` links use
`max_links_per_entry`). GeoRSS and GML geometries are capped at `max_geo_points` points (#596). Truncation by `max_text_length`
and `max_attribute_length` counts bytes and cuts at a character boundary, so a result never
exceeds the limit (#618). An XML text field over `max_text_length` is truncated and sets `bozo`
([[text-processing/spec]] FR-006). `ParserLimits` and `ParseOptions` are built with `with_*`
builders (one per field), see FR-012.

| Field | default | strict | permissive |
|-------|---------|--------|------------|
| max_entries | 10000 | 1000 | 100000 |
| max_links_per_feed / _entry | 100 / 50 | 20 / 10 | 500 / 200 |
| max_authors / max_contributors | 20 / 20 | 5 / 5 | 100 / 100 |
| max_tags | 100 | 20 | 500 |
| max_content_blocks / max_enclosures | 10 / 20 | 3 / 5 | 50 / 100 |
| max_namespaces | 100 | 20 | 500 |
| max_nesting_depth / max_html_nesting_depth | 100 / 100 | 50 / 50 | 200 / 200 |
| max_geo_points | 10000 | 1000 | 100000 |
| max_text_length | 10 MiB | 1 MiB | 50 MiB |
| max_feed_size_bytes | 100 MiB | 10 MiB | 500 MiB |
| max_attribute_length | 64 KiB | 8 KiB | 256 KiB |
| max_podcast_soundbites / transcripts / funding | 10 / 20 / 20 | 5 / 5 / 5 | 50 / 100 / 50 |
| max_podcast_persons / podroll | 50 / 50 | 10 / 10 | 200 / 200 |
| max_value_recipients / max_podcast_value_time_splits | 20 / 20 | 5 / 5 | 50 / 50 |
| max_podcast_alternate_enclosures / _sources | 20 / 10 | 5 / 3 | 100 / 50 |
| max_podcast_social_interact / txt / follow / chat | 20 each | 5 each | 100 each |
| max_json_extensions | 100 | 20 | 500 |
| max_json_extension_memory_bytes | 32 MiB | 4 MiB | 256 MiB |

**Priority**: must

### FR-007

WHEN `ParseOptions::strict()` is used THE SYSTEM SHALL also disable relative URL resolution;
`permissive()` disables sanitization.

**Priority**: must

### FR-008

WHEN a URL is validated for fetching or safe resolution THE SYSTEM SHALL accept only `http` and
`https` and reject localhost names, internal suffixes (`.local`, `.localhost`, `.internal`,
`.intranet`, `.corp`, `.home`, `.lan`), cloud metadata hosts, and non-public IPv4 and IPv6
ranges (private, loopback, link-local, multicast, documentation, reserved, carrier-grade NAT,
IPv4-mapped, IPv4-compatible and NAT64 embeddings and other IANA special-purpose blocks). The
reason is a typed `SsrfRejection` (rule enum `SsrfRule`); `ssrf::validate_url` returns
`Result<Url, UrlRejection>` and `ssrf::validate_ip_addr` returns `Result<(), SsrfRejection>`
(#634).

**Priority**: must

### FR-009

WHEN `resolve_safe` handles a feed link THE SYSTEM SHALL return the original text for `file:`,
`data:`, `javascript:`, `ftp:` and `gopher:` results and an empty string for an absolute
`http(s)` URL pointing to a blocked host.

**Priority**: should

### FR-010

WHEN a feed-level value would be copied into entries or text constructs THE SYSTEM SHALL apply these
fixed limits, without `bozo`, whatever `ParserLimits` profile is selected:

| Value | Limit | Over the limit |
|-------|-------|----------------|
| `xml:lang`, JSON Feed `language` | 64 bytes | Treated as absent |
| Base URL | 512 bytes | Previous base stays in effect ([[text-processing/spec]] FR-005) |
| Feed authors (name, email, URI and avatar; in Atom also `author`) | 2048 bytes in total | No entry inherits authors, `author` or `author_detail`; the feed keeps them |

Entries with their own authors are unaffected. `skipdays` is limited to the seven weekday names
([[core-parsing/spec]] FR-007).

**Priority**: must

### FR-011

WHEN a limit applies inside a single value THE SYSTEM SHALL enforce it without failing the parse:
JSON Feed strings by `max_text_length` ([[json-feed/spec]] FR-012); JSON Feed extension values by
serialized size, weighted node count and the per-document memory budget ([[json-feed/spec]] FR-007); markup inside an XML text element by
`max_nesting_depth`, with `bozo` ([[core-parsing/spec]] FR-021); Atom xhtml constructs by `max_nesting_depth` and `max_text_length` while reading, with `bozo` ([[core-parsing/spec]] FR-022).

**Priority**: must

### FR-012

WHEN a caller configures limits THE SYSTEM SHALL offer, for every `ParserLimits` field, a
`with_<field>` builder (generated by the `#[doc(hidden)]` macro `__parser_limit_fields!`, which
also generates the struct and `Default`) and `ParseOptions::{with_limits, with_sanitize_html,
with_resolve_relative_uris}`. `ParserLimits` and `ParseOptions` are `#[non_exhaustive]`, so
callers build them with `Default`, `strict()`, `permissive()` or the builders. Both bindings
expose every limit: Python `ParserLimits(*, <limit>=None, ...)` and Node `ParseOptions.limits`
([[python-bindings/spec]] FR-003, [[node-bindings/spec]] FR-003). An omitted limit keeps the core
default (#633).

**Priority**: must

### FR-013

WHEN an XML end tag does not match the innermost open element THE SYSTEM SHALL resynchronise
instead of aborting: `XmlReader` keeps its own stack of open element names (quick-xml end-name
checks are off), synthesizes end events for the unclosed inner elements, drops an end tag that
matches no open element, and sets `bozo` ("Mismatched or unmatched end tag"). The stack is capped
at `max_nesting_depth` names; deeper elements are counted without their names and any end tag
closes one of them. The enclosing item and later items are kept (#641).

**Priority**: must

### FR-014

WHEN a Media RSS title or description fills an empty `entry.title` or `entry.summary` THE SYSTEM SHALL
clear the paired `*_detail`, so the value is sanitized like markup (FR-001, FR-002).

**Priority**: must

## 4. Non-Functional Requirements

### NFR-SEC-001

DTD entities are never expanded.

### NFR-SEC-002

`cargo deny check` passes in CI for the workspace and for `fuzz/Cargo.toml`; Dependabot covers
both. `libfuzzer-sys` has a crate-specific NCSA licence exception.

### NFR-REL-001

`cargo-fuzz` targets in `fuzz/` (outside the workspace, pinned nightly) cover `parse_bytes`,
`parse_with_limits` (strict), `detect_format`, `date_parsing`, `sanitize` and `encoding`
(decoding with an HTTP hint). `.github/workflows/fuzz.yml` runs each for 60 seconds on pull
requests matching its path filter and for 900 seconds weekly. It is not a required check.

### NFR-REL-002

Property tests (`test_576_properties.rs`, `proptest`) check that `parse_date` never panics and
round-trips RFC 3339 and RFC 2822 timestamps, and that parsing arbitrary, truncated and spliced input
never panics and respects the limits (#576).

## 5. Data Model

`ParseOptions { resolve_relative_uris, sanitize_html, limits }`, `ParserLimits` (`Copy`),
`LimitError`; all three `#[non_exhaustive]`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| JSON Feed titles and summaries | Typed HTML, therefore sanitized |
| Oversized text | Limit applied during parsing (XML: truncated with `bozo`), sanitization afterwards |
| Mismatched or stray end tag | Resynchronised, enclosing item kept, `bozo` (FR-013) |
| Person names, tags, podcast fields, media credit, `json_extensions` | Not sanitized: consumers must escape |
| `javascript:` link in a feed | FR-009 returns it unchanged; it is not removed |
| URL fields not passed through `resolve_safe` (for example JSON Feed URLs) | Not validated |

## 7. Success Criteria

`test_sanitize_wiring.rs`, `test_parser_limits.rs`, `test_url_security.rs`,
`test_adversarial_input.rs`, `test_acceptance_collection_limits.rs`,
`test_itunes_category_limit.rs`, `test_element_lang_cap.rs`, `test_json_extension_memory.rs`,
`test_nested_text_and_empty_values.rs` and
`test_acceptance_inheritance_bounds.rs`, `test_633_limits_builders.rs`,
`test_641_mismatched_end_tags.rs`, `test_641_639_regressions.rs`, `test_621_prose_markup.rs` and `test_576_properties.rs` pass; the fuzz targets run without crashes.

## 8. Agent Boundaries

### Always
- Add new HTML-bearing fields to `sanitize_feed`.
- Apply a limit to every new input-fed collection.

### Ask First
- Changing the sanitizer allow-list or limit defaults.

### Never
- Weaken SSRF checks or default sanitization.

## 9. Known Discrepancies and Open Items

- 6to4 `2002::/16` embedded IPv4 is not unwrapped (documented in `util/ssrf.rs`).
- `javascript:` and `data:` URIs pass through URL fields (#683).
- Sanitization time is quadratic on text with many bare `&` (#684).
- Former draft 002: shipped by #438 as option A (wired). `resolve_relative_uris` was wired too.
  Deviations from the draft: sanitization is one post-parse pass; JSON plain-text fields are
  treated as HTML; a nesting guard was added.
- `unsafe_code` is `forbid` in `feedparser-rs` and `feedparser-rs-py` (`#![forbid(unsafe_code)]`); the workspace lint stays `deny` because `#[napi]` (napi-derive 3.7.2) emits `allow(unsafe_code)`, so `feedparser-rs-node` cannot forbid it (#571).

## See Also

- [[MOC-specs]]
- [[http-fetching/spec]]
