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
title, subtitle and summary, except values that are `text/plain` (FR-002). A field without a
type of its own is sanitized only when it has markup ([[text-processing/spec]] FR-011).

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
`alt, cite, class, href, id, src, title`, allow URL schemes `http`, `https`, `mailto` in every
URL attribute, `cite` included (`ammonia` 4.2.7 or newer, #709), and add
`rel="nofollow noopener noreferrer"` to links.

**Priority**: must

### FR-005

WHEN markup nests deeper than `max_html_nesting_depth` or has more than 10000 tags in a field,
or its serialization cost exceeds 256 work units per input byte, THE SYSTEM SHALL return the whole
field as escaped plain text (references decoded once, then escaped; no tag survives). Parsing
sanitization, `sanitize_html` and `strip_tags` all apply these guards, the nesting guard first.

The same fallback applies when a field has any of:

- more than 1024 attributes on one tag, duplicates included;
- more than 16 `<html>` start tags, wherever they stand in the field;
- open formatting elements weighing over 256, where one element weighs 1 plus, for each of its
  attributes, 1 + name length in bytes / 64 (integer division).

The attribute count follows every `<` or `</` before an ASCII letter as a tag, so it is never
below the count of the tags the tokenizer reads. Accepted limitation: a script or comment with
`<` followed by a letter and more than about 1024 words before the next `>` makes the whole field
escaped text.

The cost is the work of the `html5ever` serializer, which rescans for every `&` and every byte
0xC2 (U+0080 to U+00BF): it is computed by a pre-flight that builds the same tree `ammonia` builds
(same parser, `div` context) and only counts. Inputs that cannot exceed the budget skip it: those
without a tag and with at most 256 specials, and those whose formatting elements are absent or
plainly nested and that either have no special or are not rewritten from the value and have at most
64 (#720). A special is a byte 0xC2 (counted 1) or an `&` (counted 2); without cloned elements the
rescans then stay within the budget. Within
the budgets of this requirement and FR-018 the output is byte-identical to sanitizing without the
guards (#684).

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
site-local `fec0::/10`, IPv4-mapped, IPv4-compatible, IPv4-translated, NAT64 and 6to4 embeddings
and other IANA special-purpose blocks, exactly as in FR-019; host names as in FR-020). The
reason is a typed `SsrfRejection` (rule struct `SsrfRule`); `ssrf::validate_url` returns
`Result<Url, UrlRejection>` and `ssrf::validate_ip_addr` returns `Result<(), SsrfRejection>`
(#634).

**Priority**: must

### FR-009

WHEN a parse result is returned THE SYSTEM SHALL blank every URL-valued output field (feed,
entry and source links, `href`, image, icon, logo, person `uri` and avatar, enclosure, content
`src` and base, media, iTunes, podcast and threading URLs) whose scheme is not acceptable, always:
also with `sanitize_html=false` and under `permissive()`, with no opt-out (#683).

- Acceptable are Python feedparser's `ACCEPTABLE_URI_SCHEMES` plus `tel`; a relative reference is
  untouched. The scheme is read as a browser reads it (leading controls and spaces, and tabs and
  line breaks anywhere, are ignored; case-insensitive), so `javascript:`, `data:` and `vbscript:`
  are blanked.
- A link or enclosure whose URL is blanked is not stored as `link`, in `links` or in
  `enclosures`, so it cannot replace a good one; its item is kept.
- Not scrubbed: `ParsedFeed::href`, ids, namespaces, `json_extensions`, and the identifiers
  `Tag::scheme`, `MediaRating::scheme`, `MediaCredit::scheme` and `GeoLocation::srs_name`, which can
  hold any URI: consumers must not render them as links without their own check.
- `resolve_safe` returns an empty string for an unacceptable scheme and for an absolute `http(s)`
  URL pointing to a blocked host; `file:`, `ftp:` and `gopher:` results keep the original text.
- The scrub takes every result struct apart without `..`, nested ones without a link-valued field
  included, so a new field of a known struct does not compile until classified (#722, #727). A
  field that holds a result struct is bound by name, never `_`; the compiler does not enforce this
  part.
- The URL fields of the result types are `Url` (`Option<Url>` where optional), and `Url::new`, the
  `From` impls and deserialization store a string with an unacceptable scheme as `""`, so no public
  path builds a `Url` with one (#797). Only the scheme is checked: this is not SSRF protection, and
  a URL from a feed still needs `http::validate_url` (FR-008) before it is fetched. `Url::accepted`
  (crate-private) tells a rejected value from an empty one.
- `FromAttributes for Link` returns `None` for a rejected `href`.
- The scrub still runs on the results of `parse`, `parse_with_limits`, `parse_with_options`,
  `parse_str_with_options`, `parse_with_content_type`, `parse_with_base` and `parse_url*`.
- Python, Node.js and JSON keep string types.

A blank URL (empty, only whitespace and C0 controls, or emptied for its scheme or host) SHALL NOT
replace a non-blank one stored earlier for the same field; over nothing it is stored as written or as
`""` (#801). This holds for RSS `docs`, item `comments`, `wfw:commentRss`, `itunes:new-feed-url`,
Atom `icon` and `logo`, image `url` and `link`, textInput `link`, `license` (`cc:license` and
unprefixed, feed and entry) and the `uri` of one person element.

- An element that carries a URL is kept or replaced whole, so its name or title and their bases are
  never paired with another element's URL: a later `<image>`, `<textInput>`, Atom `<generator>`,
  `podcast:chapters`, RSS `<source>` or `media:copyright` with a blank URL does not replace one with
  a good URL. A later `<textInput>`, `<source>` or `<generator>` with no URL at all still replaces
  it (#814).
- A rejected person `uri` counts toward the FR-010 author limit and the blank-person test only when
  it is what leaves the `uri` blank.
- Not covered: an `id` is not a URL field and keeps its last non-empty value, so a later id with a
  rejected scheme can still leave a `link` promoted from it as `""`; Atom `link` slots are filled
  once, so an `href` of spaces hides a later good one (#815).

**Priority**: must

### FR-010

WHEN a feed-level value would be copied into entries or text constructs THE SYSTEM SHALL apply these
fixed limits, without `bozo`, whatever `ParserLimits` profile is selected:

| Value | Limit | Over the limit |
|-------|-------|----------------|
| `xml:lang`, JSON Feed `language` | 64 bytes | Treated as absent |
| Base URL | 512 bytes | Previous base stays in effect ([[text-processing/spec]] FR-005) |
| Feed authors (name, email, URI and avatar; in Atom also `author`) | 2048 bytes in total | No entry inherits authors, `author` or `author_detail`; the feed keeps them |

Entries with their own authors are unaffected. JSON Feed author URLs are resolved first, so the cap
counts resolved bytes. `skipdays` is limited to the seven weekday names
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
at `max_nesting_depth` names. Of the deeper elements the outermost ones are kept by name, up to
`max_entries * 8` clamped to 4096..=1048576 (the record cap of [[core-parsing/spec]] FR-023, #763), so
their end tags close their own element and the ones left open inside it are recorded
([[core-parsing/spec]] FR-023); a stray end tag there is dropped. Elements beyond that are counted
without names, and an end tag that matches no tracked element closes one of them. The enclosing item
and later items are kept (#641, #686).

**Priority**: must

### FR-014

WHEN a Media RSS title or description fills an empty `entry.title` or `entry.summary` THE SYSTEM SHALL
clear the paired `*_detail`, so the value is sanitized like markup (FR-001, FR-002).

**Priority**: must

### FR-015

WHEN the sanitizer parses markup THE SYSTEM SHALL run exactly one `html5ever` version, the one
`ammonia` uses, so the pre-flight of FR-005 counts the same tree; `deny.toml` bans a second
version (#684).

**Priority**: must

### FR-016

WHEN a value is typed `text/plain`, including Atom text constructs without `type` and JSON Feed
`title`, `description` and `summary`, THE SYSTEM SHALL return it unsanitized and unescaped, even if
it looks like markup. The consumer must escape it before rendering as HTML. This is a deliberate
decision (#694): RFC 4287 and the JSON Feed specification declare these values plain text, and
escaping or sanitizing them corrupts valid data.

**Priority**: must

### FR-017

WHEN a value without a declared type has no markup signal ([[text-processing/spec]] FR-012) THE
SYSTEM SHALL leave it unsanitized. WHEN it only looks like markup (a lookalike, same requirement)
and `sanitize_html` is true THE SYSTEM SHALL escape `&`, `<` and `>` instead of stripping (#739).
An unsanitized value is not HTML-inert and consumers must escape it.
As defence in depth, inserted unescaped into element content and followed by markup of the
consumer, it cannot:

1. give an element an attribute value taken from itself;
2. create an active element or a closed custom element (but see the `@` exemption below);
3. leave an absorbing element open, where it would take the attributes of the consumer's next tag;
4. emit an end tag, comment, doctype or bogus comment that reaches past the value.

It can create other elements and leave them open (a closed `<form>` or `<table>` without attributes
is plain; an unclosed `a`, `img` or custom element takes the attribute names of the next consumer
tag), hide its own text in a closed bogus comment and change layout. Not covered: insertion into
attribute values, RCDATA or script context, next to another unescaped feed value, inside `<svg>` or
`<math>`, tree-builder effects and page-defined custom elements. A closed tag whose name holds both
`-` and `@` is not counted as a custom element (it is not a valid custom element name).

A property test in `test_716_plain_text_with_angle_brackets.rs` checks clauses 1 to 4 on the
`html5ever` tokenizer.

**Priority**: must

### FR-018

WHEN sanitizing a single field THE SYSTEM SHALL keep the generated output and the work spent on it
proportional to the size of the input. A field over the budget is returned as escaped plain text,
as in FR-005.

URLs resolved inside HTML ([[text-processing/spec]] FR-005) are charged to a separate budget of 16
(markup) and 256 (rescans) per byte of the value, without the floor that short fragments get.
Resolution stops at the first URL that does not fit, and it and the later ones stay as written, so a
very short value under a base of about 270 bytes or more can keep a relative link (#768). A resolved
URL replaces the written one only when it is `http` or `https`.

Links resolved under an inner `xml:base` ([[text-processing/spec]] FR-005) are charged to the same
budget. The rewritten markup is checked again against the nesting, tag and serialization bounds of
FR-005, with the budget of the original value. When it is out of bounds the markup without the
rewrite is used, with a fresh URL budget, and links under an inner base then resolve against the
base of the value instead of staying as written (#788).

**Priority**: must

### FR-019

WHEN an IP address is validated (URL literal or resolved address) THE SYSTEM SHALL judge it against
the IANA IPv4 and IPv6 Special-Purpose Address Registries (retrieved 2026-12-23) by the most
specific row that contains it, and return the reason of a rejection (`SsrfRule`):

1. An address whose row is not globally reachable, any multicast address and any site-local address
   (`fec0::/10`), is rejected, except IPv4-mapped addresses, which clause 3 judges.
2. An address whose row is `N/A` or empty is rejected, or is 6to4 and judged by clause 3.
3. An IPv4-mapped, IPv4-compatible (except `::` and `::1`), IPv4-translated (`::ffff:0:0:0/96`),
   NAT64 (`64:ff9b::/96`) or 6to4 (`2002::/16`) address is rejected exactly when the embedded IPv4
   address is, with that address and its reason.
4. Every address of the following globally reachable rows is rejected, and nothing else beyond
   clauses 1 to 3 is: 192.0.0.9/32, 192.0.0.10/32,
   192.31.196.0/24, 192.52.193.0/24, 192.175.48.0/24, 2001:1::1/128, 2001:1::2/128,
   2001:1::3/128, 2001:3::/32, 2001:4:112::/48, 2001:20::/28, 2001:30::/28, 2620:4f:8000::/48.

**Priority**: must
**Formal**: policy
**Formal target**: L2

### FR-020

WHEN a host name is validated THE SYSTEM SHALL ignore ASCII case and trailing dots and reject it
exactly when the resulting name is `localhost`, `localhost.localdomain`, `127.0.0.1`, `::1`,
`[::1]`, `metadata.google.internal`, `169.254.169.254`, `metadata` or `metadata.azure.com`, or
ends in `.local`, `.localhost`, `.internal`, `.intranet`, `.corp`, `.home` or `.lan`.

**Priority**: must
**Formal**: policy
**Formal target**: L2

### FR-021

WHEN a host name is resolved for a connection THE SYSTEM SHALL pass on an address if and only if it
is a resolved address that FR-019 allows, keeping the resolution order, and SHALL fail with
`NoPublicAddress` when no address remains.

**Priority**: must
**Formal**: invariant
**Formal target**: L2

### FR-022

WHEN sanitizing, `sanitize_html` and `strip_tags` included, meet an element that `ammonia` would
delete together with its content because its name is an SVG or MathML one (216 names, such as
`set`, `int` or `list`; `script`, `style`, `svg`, `math` and `image` are not among them) THE SYSTEM
SHALL rename it with an `x-` prefix before `ammonia` runs, so that the element is unwrapped and its
text kept (#787). `ammonia` runs after the renaming, so no safety property depends on it. The guards
of FR-005 and FR-018 count the renamed markup; the escaped fallback uses the original value.

`desc`, `mi`, `mo`, `mn`, `ms`, `mtext` and `annotation-xml` hold HTML inside `svg` and `math`:
there their tags keep their name, so content hidden there stays hidden. An end tag of these names is
renamed only when it closes a renamed start tag.

Where a value is inside `svg` or `math` is told from its tags, without building the tree:

- a `svg` or `math` start tag that is not self-closed opens it, and the matching end tag closes it;
- `desc`, `foreignObject` and `title` in `svg`, `mi`, `mo`, `mn`, `ms` and `mtext` in `math`, and
  `annotation-xml` with an `encoding` of `text/html` or `application/xhtml+xml`, hold HTML;
- the start tags that the HTML standard lists as breaking out of foreign content, `font` with
  `color`, `face` or `size`, `</p>`, `</br>` and an end tag that closes a renamed holder leave it;
- raw text elements are passed over in HTML content only;
- in doubt, as after `</div>` closed around an `svg`, the value counts as still inside.

**Priority**: must

### FR-023

WHEN `util::sanitize::sanitize_feed_keeping_blocks(feed, limits)` is called THE SYSTEM SHALL
sanitize the same fields as `sanitize_feed`, with the same bounds, escaping and plain-text
exemptions and without resolving relative URLs, except that the elements named in
`util::sanitize::UNWRAPPED_BLOCKS` stay, with allow-listed attributes only. For a value within the
bounds, removing those tags gives the `sanitize_feed` output. The 21 names are block elements that
`SAFE_TAGS` does not hold (#804). The function is meant for text extraction; rendering uses
`sanitize_feed`. Both are Rust only.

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
(decoding with an HTTP hint). Every target has committed seeds in `fuzz/seeds/<target>/`; all but
`date_parsing` also read the two test fixture directories (#711). `.github/workflows/fuzz.yml` runs each for 60 seconds on pull
requests matching its path filter and for 900 seconds weekly. It is not a required check.

### NFR-REL-002

Property tests (`test_576_properties.rs`, `proptest`) check that `parse_date` never panics and
round-trips RFC 3339 and RFC 2822 timestamps, and that parsing arbitrary, truncated and spliced input
never panics and respects the limits (#576).

### NFR-PERF-001

Sanitization time is linear in the sanitized bytes. A 1400-item feed with many bare `&` per HTML
description parses in under 1 second in a release build at default limits.

## 5. Data Model

`ParseOptions { resolve_relative_uris, sanitize_html, limits }`, `ParserLimits` (`Copy`),
`LimitError`; all three `#[non_exhaustive]`.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| JSON Feed `title`, `description`, `summary` | `text/plain`, returned verbatim and unsanitized (FR-016) |
| Atom text construct without `type` | `text/plain`, unsanitized (FR-016) |
| Over-budget HTML | Escaped text, no tag (FR-005) |
| Script or comment with `<` before a letter and over about 1024 words before the next `>` | Whole field escaped (FR-005, accepted limitation) |
| Untyped value without a markup signal | Unsanitized, consumers must escape (FR-017) |
| Oversized text | Limit applied during parsing (XML: truncated with `bozo`), sanitization afterwards |
| Mismatched or stray end tag | Resynchronised, enclosing item kept, `bozo` (FR-013) |
| Person names, tags, podcast fields, media credit, `json_extensions` | Not sanitized: consumers must escape |
| `javascript:` or `data:` URL in any format | Blanked, and not stored as a link or enclosure (FR-009) |
| `tel:` URL | Kept (FR-009) |
| `a <set> b` | `a` and `b` are kept, the tag is dropped (FR-022) |
| `<svg><set>hid</set></svg>z` | `z` (FR-022) |
| `Url::new("javascript:x")` | `""` (FR-009) |

## 7. Success Criteria

`test_sanitize_wiring.rs`, `test_parser_limits.rs`, `test_url_security.rs`,
`test_adversarial_input.rs`, `test_acceptance_collection_limits.rs`,
`test_itunes_category_limit.rs`, `test_element_lang_cap.rs`, `test_json_extension_memory.rs`,
`test_nested_text_and_empty_values.rs` and
`test_acceptance_inheritance_bounds.rs`, `test_633_limits_builders.rs`,
`test_641_mismatched_end_tags.rs`, `test_641_639_regressions.rs`, `test_621_prose_markup.rs`,
`test_576_properties.rs`, `test_683_url_schemes.rs`, `test_684_sanitizer_linear.rs`,
`test_694_plain_text_typing.rs`, `test_709_cite_scheme.rs`,
`test_716_plain_text_with_angle_brackets.rs`, `test_sanitizer_tag_bounds.rs`,
`acceptance_787_sanitizer_names.rs`, `acceptance_787_sanitizer_names_holdout.rs`,
`test_787_foreign_content.rs`, `acceptance_720_preflight_cost.rs`, `acceptance_801_blank_url.rs`,
`acceptance_804_keeping_blocks.rs` and their `_holdout` files, `test_801_blank_values.rs`,
`test_788_inner_base_bounds.rs`, `acceptance_797_url.rs`,
`acceptance_797_url_holdout.rs`, `acceptance_797_url_types.rs`, the drift test of the renamed names
in `util/foreign_names.rs`, the sink-equality
property test in `util/html_cost.rs` and the attribute-count property test in `util/tag_bounds.rs`
pass; the fuzz targets run without crashes.

## 8. Agent Boundaries

### Always
- Add new HTML-bearing fields to `sanitize_feed`.
- Apply a limit to every new input-fed collection.

### Ask First
- Changing the sanitizer allow-list or limit defaults.

### Never
- Weaken SSRF checks, the URL scheme allow-list, or default sanitization of values typed as
  markup. Values typed `text/plain` by FR-002 and [[text-processing/spec]] FR-011 are outside
  sanitization by design (FR-016).

## 9. Known Discrepancies and Open Items

- FR-019 to FR-021 are formalized in `formal/` (Lean model, statements, proofs, `trace.yaml`);
  `formal/Extracted/` adds the L3 proof that `classify_v4` and `classify_v6`, extracted with Charon
  and Aeneas, equal the model.
- Where the FR-005 skip applies, a summary with `&amp;` costs about 1.11 times the instructions of
  the same summary without it (was 1.69, gate 1.15; the release-only gate test has little headroom in
  time on a loaded machine and CI does not run it). Values with more than 64 specials or with loosely
  nested formatting still pay the second parse (#720 remainder, #811).
- `strip_tags` of sanitized output can exceed the tag limit, because sanitizing writes omitted end
  tags, and then returns escaped text (#809).
- The `sanitize` fuzz target does not call `sanitize_feed_keeping_blocks` (#813).
- `acceptance_797_url` tests need the `serde` feature to compile (#816).
- The `html5ever` serializer itself remains quadratic; the guard only bounds it (#721).
- `Url` guarantees the scheme only (FR-009); it is not SSRF protection.
- Mutation survivors accepted in `util/html_cost.rs`: two equivalent fast-path mutants and two in
  `TreeSink` methods that predate #740; `util/url_scheme.rs` has none.
- Some plain text is still typed HTML and sanitized, or typed `text/html` and escaped
  ([[text-processing/spec]] section 9).
- Former draft 002: shipped by #438 as option A (wired). `resolve_relative_uris` was wired too.
  Deviations from the draft: sanitization is one post-parse pass; a nesting guard was added.
- `unsafe_code` is `forbid` in `feedparser-rs` and `feedparser-rs-py` (`#![forbid(unsafe_code)]`); the workspace lint stays `deny` because `#[napi]` (napi-derive 3.7.2) emits `allow(unsafe_code)`, so `feedparser-rs-node` cannot forbid it (#571).
- Limits of the tag scanner behind FR-022 and the inner bases, none of which affects what
  `ammonia` removes:
  - text after a listed name that really stands in `svg` or `math` is dropped as before, also when
    the `svg` or `math` is never closed;
  - `CDATA` sections in `svg` and `math` are not known to it, which changes only which names are
    renamed and which links are resolved;
  - an `svg` directly in `math` is taken for SVG, and an end tag of an element that opened no
    holder closes an outer one of the same name, so such markup can show text that was hidden
    (`<math><svg><mi><br></mi><mtext><b>hid</b></mtext></svg></math>z`);
  - after an `svg` closed by an HTML end tag such as `</div>`, the `x-` prefix can show in the text
    of `iframe`, `noembed`, `noframes`, `noscript`, `textarea`, `title` or `xmp` that is left
    unclosed or follows a breakout tag inside it.
- A value with inner-base links whose URL is full of `&` costs about 12 to 14 times the CPU of the
  same value without the recheck of FR-018; it grows linearly.

## See Also

- [[MOC-specs]]
- [[http-fetching/spec]]
