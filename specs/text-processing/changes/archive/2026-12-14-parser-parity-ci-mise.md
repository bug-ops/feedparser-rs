---
tags:
  - sdd
  - delta
  - text-processing
created: 2026-12-14
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Delta: Text typing (parser-parity-ci-mise)

Issues: #716.

## ADDED

### FR-012

WHEN a value without a declared type is classified THE SYSTEM SHALL treat it as markup only if it
holds one of the following (`has_markup_signal`, `util/sanitize.rs`; one linear pass, no
allocation). "Closed" means a `>` follows; the tag name ends at whitespace, `/` or `>`.

| Construct | Markup when |
|-----------|-------------|
| `&` | it starts a complete reference (`&name;`, `&#d;`, `&#xh;`) |
| `<!` | always |
| `</` and a letter | always |
| `</` and any other character except `>`, `</` at the end, or `<?` | no `>` follows |
| `<` and a letter | the tag holds `=` before its `>` (or the end); or it is closed and its name holds `-` and no `@`; or its name is an active element, closed or not; or it is closed and named `br`, `hr`, `wbr` (any case) or lowercase `p`; or it is unclosed and names an absorbing element |

Active elements: `frameset iframe math noembed noframes noscript plaintext script style svg template
textarea title xmp`. Absorbing elements: `applet audio base button embed form frame input isindex
link meta object portal source track video`. Both lists ignore ASCII case.

So `Vec<T> guide`, `Option<A>`, `if a<b then`, `List<?> api`, `Box<U>`, `Pin<P>` and
`Re: <jane@my-company.com>` are plain text. Any other attribute-less opening tag is plain, as in
Python feedparser, which types a value as HTML only with an end tag or a reference. Deviations from
it: the other rows of the table also mark markup.

**Priority**: must

## MODIFIED

### FR-011

Old:

> A value has markup when it holds `<` followed by an ASCII letter, `/`, `!` or `?`, or a complete
> character reference (`&name;`, `&#d;`, `&#xh;`). A `text/plain` value

New:

> Whether a value has markup is decided by FR-012. A `text/plain` value

### Success criteria

Old:

> `test_704_utf16_and_macroman.rs`,

New:

> `test_704_utf16_and_macroman.rs`,
> `test_716_plain_text_with_angle_brackets.rs`,

## REMOVED

### Open item #716

> - Plain text with a letter after `<` (for example `Vec<T>`) is taken for markup and the bracketed
>   text is dropped by sanitization (#716).
