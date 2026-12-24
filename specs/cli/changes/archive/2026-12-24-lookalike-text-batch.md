---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: lookalike-text-batch (cli)

> [!info]
> Merged into the spec. Change set: #778 to #785.

## MODIFIED

### FR-003

Old:

~~~text
THE SYSTEM SHALL use `ParseOptions::default()` (sanitization and relative URI resolution on) with
`max_feed_size_bytes` lowered to 32 MiB. Local files and standard input are read at most one byte
past that bound, rejected as `too_large` beyond it, and parsed with `parse_with_options`.
~~~

New:

~~~text
THE SYSTEM SHALL parse with relative URI resolution on, sanitization off and `max_feed_size_bytes`
lowered to 32 MiB, rename the dropped block tags (FR-010), then call `sanitize_feed` with the same
limits, so that no unsanitized value is used (#784). Local files and standard input are read at most
one byte past that bound, rejected as `too_large` beyond it, and parsed with `parse_with_options`.
~~~

### FR-007

Old:

~~~text
A relative Atom `id` is resolved against the document base
~~~

New:

~~~text
Because of FR-003 the hashed body and title hold dropped block tags as `div`, and relative links
inside them as written, so they do not depend on the document base (#784).

A relative Atom `id` is resolved against the document base
~~~

### FR-010

Old:

~~~text
- Runs of blank lines collapse to one. Titles are a single line.
~~~

New:

~~~text
- The block tags that sanitizing removes (`address article aside center details dialog dir fieldset
  figcaption figure footer form header hgroup legend main menu nav search section summary`) are
  renamed to `div` before sanitizing (FR-003), in the feed title, entry title and summary with their
  details, and content, so they separate words too (#784). Values typed plain are skipped, a value is
  touched only if it holds `</` followed by a letter (so lookalikes such as `List<Address>` stay), and
  tags between an opener of `iframe noembed noframes noscript plaintext textarea title xmp` and its
  end tag stay as written, since their content is shown as text.
- Runs of blank lines collapse to one. Titles are a single line.
~~~

### section 9

Old:

~~~text
- Words can still join in `text` at elements that core sanitizing strips before `fprs` reads the
  value (`section`, `article`, `figure`, `figcaption`, `address` and similar) (#784).
~~~

New:

~~~text
- Known limits of the block renaming (FR-010), all rare and without safety effect (#792):
  - words still join in a value without any end tag (`a<section>b<br>c`), and after a raw-text opener
    that is no real element and has no end tag, in a comment, `script` or attribute
    (`<!-- <title> --><section>a</section><section>b</section>` gives `ab`);
  - `<section class="x">a<section class="y">b` gives `ab`, and `<br>intro<center>body` gives
    `introbody`;
  - a stray renamed end tag can close a real `div`: in `<button>w0<div></article>w1</button>w2`,
    `w1` and `w2` join;
  - a renamed tag inside `svg` ends it, so text dropped before is shown (still sanitized);
  - unclosed inner blocks add up once all are `div`: `<article><section>w</article>` repeated 101
    times exceeds the nesting limit, and the value is shown escaped, with its tags.
~~~
