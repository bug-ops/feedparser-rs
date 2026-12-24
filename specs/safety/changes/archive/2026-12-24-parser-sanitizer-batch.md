---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: parser-sanitizer-batch (safety)

> [!info]
> Merged into the spec.

## ADDED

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

## MODIFIED

### FR-009 (first bullets of the URL type)

Old:

~~~text
- `Url` construction does not validate: `Url::new`, the `From` impls and deserialization accept any
  string, and its API docs say so. Results of `parse`, `parse_with_limits`,
  `parse_with_options`, `parse_str_with_options`, `parse_with_content_type`, `parse_with_base` and
  `parse_url*` are scrubbed; a value the caller builds or deserializes is not checked.
~~~

New:

~~~text
- The URL fields of the result types are `Url` (`Option<Url>` where optional), and `Url::new`, the
  `From` impls and deserialization store a string with an unacceptable scheme as `""`, so no public
  path builds a `Url` with one (#797). Only the scheme is checked: this is not SSRF protection, and
  a URL from a feed still needs `http::validate_url` (FR-008) before it is fetched. `Url::accepted`
  (crate-private) tells a rejected value from an empty one.
- `FromAttributes for Link` returns `None` for a rejected `href`.
- The scrub still runs on the results of `parse`, `parse_with_limits`, `parse_with_options`,
  `parse_str_with_options`, `parse_with_content_type`, `parse_with_base` and `parse_url*`.
- Python, Node.js and JSON keep string types.
~~~

### FR-018 (inner bases)

Old:

~~~text
very short value under a base of about 270 bytes or more can keep a relative link (#768). A resolved
URL replaces the written one only when it is `http` or `https`.
~~~

New:

~~~text
very short value under a base of about 270 bytes or more can keep a relative link (#768). A resolved
URL replaces the written one only when it is `http` or `https`.

Links resolved under an inner `xml:base` ([[text-processing/spec]] FR-005) are charged to the same
budget. The rewritten markup is checked again against the nesting, tag and serialization bounds of
FR-005, with the budget of the original value. When it is out of bounds the markup without the
rewrite is used, with a fresh URL budget, and links under an inner base then resolve against the
base of the value instead of staying as written (#788).
~~~

### Edge cases

Old:

~~~text
| `tel:` URL | Kept (FR-009) |
~~~

New:

~~~text
| `tel:` URL | Kept (FR-009) |
| `a <set> b` | `a` and `b` are kept, the tag is dropped (FR-022) |
| `<svg><set>hid</set></svg>z` | `z` (FR-022) |
| `Url::new("javascript:x")` | `""` (FR-009) |
~~~

### Success criteria

Old:

~~~text
`test_716_plain_text_with_angle_brackets.rs`, `test_sanitizer_tag_bounds.rs`, the sink-equality
~~~

New:

~~~text
`test_716_plain_text_with_angle_brackets.rs`, `test_sanitizer_tag_bounds.rs`,
`acceptance_787_sanitizer_names.rs`, `acceptance_787_sanitizer_names_holdout.rs`,
`test_787_foreign_content.rs`, `test_788_inner_base_bounds.rs`, `acceptance_797_url.rs`,
`acceptance_797_url_holdout.rs`, `acceptance_797_url_types.rs`, the drift test of the renamed names
in `util/foreign_names.rs`, the sink-equality
~~~

### Section 9 (URL type)

Old:

~~~text
- Accepted non-goal of #722: `Url` accepts any scheme, so the allow-list depends on the post-parse
  pass, not on the type (FR-009). A validated URL type is left to #797.
~~~

New:

~~~text
- `Url` guarantees the scheme only (FR-009); it is not SSRF protection.
~~~

### Section 9 (element names)

Old:

~~~text
- Sanitizing drops the text that follows an unclosed MathML or SVG element name, such as `<int>`,
  `<set>` or `<path>` in `a <set> b` (#787).
~~~

New:

~~~text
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
~~~
