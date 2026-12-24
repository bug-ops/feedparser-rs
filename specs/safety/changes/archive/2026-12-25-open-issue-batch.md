---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: open-issue-batch (safety)

> [!info]
> Merged into the spec. Change set: #801, #804, #720.

## ADDED

### FR-023

WHEN `util::sanitize::sanitize_feed_keeping_blocks(feed, limits)` is called THE SYSTEM SHALL
sanitize the same fields as `sanitize_feed`, with the same bounds, escaping and plain-text
exemptions and without resolving relative URLs, except that the elements named in
`util::sanitize::UNWRAPPED_BLOCKS` stay, with allow-listed attributes only. For a value within the
bounds, removing those tags gives the `sanitize_feed` output. The 21 names are block elements that
`SAFE_TAGS` does not hold (#804). The function is meant for text extraction; rendering uses
`sanitize_feed`. Both are Rust only.

**Priority**: must

## MODIFIED

### FR-005

Old:

~~~text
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
(same parser, `div` context) and only counts. Inputs that cannot exceed the budget skip it. Within
the budgets of this requirement and FR-018 the output is byte-identical to sanitizing without the
guards (#684).

**Priority**: must
~~~

New:

~~~text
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
~~~

### FR-009

Old:

~~~text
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

**Priority**: must
~~~

New:

~~~text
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
~~~

### Section 9

Old:

~~~text
- The cost pre-flight adds 27 to 35 percent per parse on HTML with `&` or U+00A0 (65 to 80 percent
  per sanitize call), above the 15 percent gate; accepted, the result is still faster than before
  (#720).
~~~

New:

~~~text
- Where the FR-005 skip applies, a summary with `&amp;` costs about 1.11 times the instructions of
  the same summary without it (was 1.69, gate 1.15; the release-only gate test has little headroom in
  time on a loaded machine and CI does not run it). Values with more than 64 specials or with loosely
  nested formatting still pay the second parse (#720 remainder, #811).
- `strip_tags` of sanitized output can exceed the tag limit, because sanitizing writes omitted end
  tags, and then returns escaped text (#809).
- The `sanitize` fuzz target does not call `sanitize_feed_keeping_blocks` (#813).
- `acceptance_797_url` tests need the `serde` feature to compile (#816).
~~~

## Deviations

- `atom:id` keeps the last non-empty value; a link promoted from it can still be `""` (accepted).
