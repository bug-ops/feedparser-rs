---
tags:
  - sdd
  - delta
created: 2026-12-14
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: plain-text-parity (text-processing)

> [!info]
> Merged into the spec. Change set: #694, #699, #704.

## ADDED

### FR-011

WHEN a text value comes from an element or member that declares no type THE SYSTEM SHALL type it by
its content (#694):

| Source | Type and value |
|--------|----------------|
| RSS 0.9x/1.0/2.0 titles, descriptions, `copyright`, iTunes and Media RSS title and description fallbacks | `text/html` when the value has markup, else `text/plain` |
| A value with child elements in a prose field | `xhtml` ([[core-parsing/spec]] FR-021) |
| Atom text constructs without `type` | `text/plain` (RFC 4287) |
| JSON Feed `title`, `description`, `summary` | `text/plain`, whatever the content |

A value has markup when it holds `<` followed by an ASCII letter, `/`, `!` or `?`, or a complete
character reference (`&name;`, `&#d;`, `&#xh;`). A `text/plain` value is returned decoded and
unescaped: `AT&T` stays `AT&T`, and a no-break space is not turned into `&nbsp;`. Values without a
`*_detail` (RSS and Atom image, textInput and source title or description, `dc_rights`, iTunes and
`media_*` fields) are changed by sanitization only when they have markup.

`text/plain` values are untrusted and unsanitized: consumers must escape them before rendering as
HTML ([[safety/spec]] FR-016).

**Priority**: must

## MODIFIED

### FR-001 BOM-less UTF-16

Old:

~~~text
after the BOM and before the UTF-16 heuristics and any header or declaration label (#590). Otherwise
~~~

New:

~~~text
after the BOM and before the UTF-16 heuristics and any header or declaration label (#590). A document
without a BOM that starts with `<?` in UTF-16LE (`3C 00 3F 00`) or UTF-16BE (`00 3C 00 3F`) is
recognized as UTF-16 (#704). Otherwise
~~~

### FR-001 labels

Old:

~~~text
declaration, then UTF-8, using `encoding_rs` labels.
~~~

New:

~~~text
declaration, then UTF-8, using `encoding_rs` labels plus the Python codec names `macroman`,
`mac_roman` and `mac-roman` for Mac Roman (#704).
~~~

### FR-003 offsets

Old:

~~~text
RFC 822, US and European forms). Values without an offset are treated as UTC.
~~~

New:

~~~text
RFC 822, US and European forms). A numeric offset written with a colon after a space
(`12:00:00 +03:00`) is accepted (#699). Values without an offset are treated as UTC.
~~~

### Success criteria

Old:

~~~text
`test_text_byte_limit.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.
~~~

New:

~~~text
`test_text_byte_limit.rs`, `test_694_plain_text_typing.rs`, `test_699_offset_with_colon.rs`,
`test_704_utf16_and_macroman.rs`, `tests/internal/decode_acceptance.rs` and unit tests pass.
~~~

### Open items

Old:

~~~text
- "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.
~~~

New:

~~~text
- "Timezone preservation" is limited to the raw `*_str` fields; parsed values are UTC.
- Plain text with a letter after `<` (for example `Vec<T>`) is taken for markup and the bracketed
  text is dropped by sanitization (#716).
- Basic ISO 8601, ordinal, week and `Sept` date forms are not parsed (#705).
~~~

## REMOVED

(none)
