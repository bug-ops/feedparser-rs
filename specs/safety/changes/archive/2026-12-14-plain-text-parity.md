---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: plain-text-parity (safety)

> [!info]
> Merged into the spec. Change set: #683, #684, #694, #709, #710.

## ADDED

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

### NFR-PERF-001

Sanitization time is linear in the sanitized bytes. A 1400-item feed with many bare `&` per HTML
description parses in under 1 second in a release build at default limits.

## MODIFIED

### FR-001

Old:

~~~text
description, iTunes subtitle and summary; entry `title`, `subtitle`, `summary`, `rights`,
`dc_rights`, `media_title`, `media_description`, `content`, source title and rights, iTunes
title, subtitle and summary.
~~~

New:

~~~text
description, iTunes subtitle and summary; entry `title`, `subtitle`, `summary`, `rights`,
`dc_rights`, `media_title`, `media_description`, `content`, source title and rights, iTunes
title, subtitle and summary, except values that are `text/plain` (FR-002). A field without a
type of its own is sanitized only when it has markup ([[text-processing/spec]] FR-011).
~~~

### FR-004

Old:

~~~text
`alt, cite, class, href, id, src, title`, allow URL schemes `http`, `https`, `mailto`, and add
~~~

New:

~~~text
`alt, cite, class, href, id, src, title`, allow URL schemes `http`, `https`, `mailto` in every
URL attribute, `cite` included (`ammonia` 4.2.6 or newer, #709), and add
~~~

### FR-005

Old:

~~~text
WHEN markup nests deeper than `max_html_nesting_depth` or has more than 10000 tags in a field
THE SYSTEM SHALL escape the whole field as plain text instead of parsing it.
~~~

New:

~~~text
WHEN markup nests deeper than `max_html_nesting_depth` or has more than 10000 tags in a field,
or its serialization cost exceeds 256 work units per input byte, THE SYSTEM SHALL return the whole
field as escaped plain text (references decoded once, then escaped; no tag survives). Parsing
sanitization, `sanitize_html` and `strip_tags` all apply these guards, the nesting guard first.

The cost is the work of the `html5ever` serializer, which rescans for every `&` and every byte
0xC2 (U+0080 to U+00BF): it is computed by a pre-flight that builds the same tree `ammonia` builds
(same parser, `div` context) and only counts. Inputs that cannot exceed the budget skip it. Within
the budget the output is byte-identical to sanitizing without the guard, so sanitization is linear
in the input (#684).
~~~

### FR-009

Old:

~~~text
WHEN `resolve_safe` handles a feed link THE SYSTEM SHALL return the original text for `file:`,
`data:`, `javascript:`, `ftp:` and `gopher:` results and an empty string for an absolute
`http(s)` URL pointing to a blocked host.

**Priority**: should
~~~

New:

~~~text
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
- Not scrubbed: `ParsedFeed::href`, ids, namespaces and `json_extensions`.
- `resolve_safe` returns an empty string for an unacceptable scheme and for an absolute `http(s)`
  URL pointing to a blocked host; `file:`, `ftp:` and `gopher:` results keep the original text.

**Priority**: must
~~~

### Edge case JSON

Old:

~~~text
| JSON Feed titles and summaries | Typed HTML, therefore sanitized |
~~~

New:

~~~text
| JSON Feed `title`, `description`, `summary` | `text/plain`, returned verbatim and unsanitized (FR-016) |
| Atom text construct without `type` | `text/plain`, unsanitized (FR-016) |
| Over-budget HTML | Escaped text, no tag (FR-005) |
~~~

### Edge case javascript link

Old:

~~~text
| `javascript:` link in a feed | FR-009 returns it unchanged; it is not removed |
| URL fields not passed through `resolve_safe` (for example JSON Feed URLs) | Not validated |
~~~

New:

~~~text
| `javascript:` or `data:` URL in any format | Blanked, and not stored as a link or enclosure (FR-009) |
| `tel:` URL | Kept (FR-009) |
~~~

### Success criteria

Old:

~~~text
`test_641_mismatched_end_tags.rs`, `test_641_639_regressions.rs`, `test_621_prose_markup.rs` and `test_576_properties.rs` pass;
~~~

New:

~~~text
`test_641_mismatched_end_tags.rs`, `test_641_639_regressions.rs`, `test_621_prose_markup.rs`,
`test_576_properties.rs`, `test_683_url_schemes.rs`, `test_684_sanitizer_linear.rs`,
`test_694_plain_text_typing.rs`, `test_709_cite_scheme.rs` and the sink-equality property test in
`util/html_cost.rs` pass;
~~~

### Agent boundaries

Old:

~~~text
- Weaken SSRF checks or default sanitization.
~~~

New:

~~~text
- Weaken SSRF checks, the URL scheme allow-list, or default sanitization of values typed as
  markup. Values typed `text/plain` by FR-002 and [[text-processing/spec]] FR-011 are outside
  sanitization by design (FR-016).
~~~

### Open items

Old:

~~~text
- `javascript:` and `data:` URIs pass through URL fields (#683).
- Sanitization time is quadratic on text with many bare `&` (#684).
- Former draft 002: shipped by #438 as option A (wired). `resolve_relative_uris` was wired too.
  Deviations from the draft: sanitization is one post-parse pass; JSON plain-text fields are
  treated as HTML; a nesting guard was added.
~~~

New:

~~~text
- The cost pre-flight adds 27 to 35 percent per parse on HTML with `&` or U+00A0 (65 to 80 percent
  per sanitize call), above the 15 percent gate; accepted, the result is still faster than before
  (#720).
- The `html5ever` serializer itself remains quadratic; the guard only bounds it (#721).
- `Url` accepts any scheme, so the allow-list depends on the post-parse pass (#722).
- The scrub does not take apart the cloud, podcast chat and location types (#727).
- The cost oracle differs from `ammonia` on selected options (#728).
- Former draft 002: shipped by #438 as option A (wired). `resolve_relative_uris` was wired too.
  Deviations from the draft: sanitization is one post-parse pass; a nesting guard was added.
~~~

## REMOVED

(none)

## Deviations

- The perf gate of at most 15 percent pre-flight overhead is exceeded (+27 to 35 percent per parse on HTML with `&` or U+00A0); accepted by the user, follow-up #720.
- `Content.base` and `TextConstruct.base` are scrubbed too, beyond the planned field list.
- Public `sanitize_html`, `strip_tags` and the nesting fallback decode references before escaping.
