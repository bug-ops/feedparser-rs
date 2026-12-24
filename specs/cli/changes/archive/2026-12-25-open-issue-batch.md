---
tags:
  - sdd
  - delta
created: 2026-12-25
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: open-issue-batch (cli)

> [!info]
> Merged into the spec. Change set: #804, #805.

## MODIFIED

### FR-003

Old:

~~~text
### FR-003: Parser configuration

THE SYSTEM SHALL parse with relative URI resolution on, sanitization off and `max_feed_size_bytes`
lowered to 32 MiB, rename the dropped block tags (FR-010), then call `sanitize_feed` with the same
limits, so that no unsanitized value is used (#784). Local files and standard input are read at most
one byte past that bound, rejected as `too_large` beyond it, and parsed with `parse_with_options`.

**Priority**: must
~~~

New:

~~~text
### FR-003: Parser configuration

THE SYSTEM SHALL parse with relative URI resolution on, sanitization off and `max_feed_size_bytes`
lowered to 32 MiB, then call `sanitize_feed_keeping_blocks` ([[safety/spec]] FR-023) with the same
limits, so that no unsanitized value is used (#784, #804). Local files and standard input are read at most
one byte past that bound, rejected as `too_large` beyond it, and parsed with `parse_with_options`.

**Priority**: must
~~~

### FR-007

Old:

~~~text
Because of FR-003 the hashed body and title hold dropped block tags as `div`, and relative links
inside them as written, so they do not depend on the document base (#784).
~~~

New:

~~~text
Because of FR-003 the hashed body and title keep their block tags (`section`, `article` and the
rest of `UNWRAPPED_BLOCKS`), and relative links inside them as written, so they do not depend on the
document base (#784). Ids of entries whose key or hashed title or body holds such a block differ
from those of builds that renamed blocks to `div` (#804).
~~~

### FR-010

Old:

~~~text
- The block tags that sanitizing removes (`address article aside center details dialog dir fieldset
  figcaption figure footer form header hgroup legend main menu nav search section summary`) are
  renamed to `div` before sanitizing (FR-003), in the feed title, entry title and summary with their
  details, and content, so they separate words too (#784). Values typed plain are skipped, a value is
  touched only if it holds `</` followed by a letter (so lookalikes such as `List<Address>` stay).
- Only tags that the HTML parser reads as HTML tags are renamed (#792). Comments, declarations,
  attribute values and the content of `iframe noembed noframes noscript plaintext script style
  textarea title xmp` stay as written, and a construct without an end leaves the rest unrenamed. An
  end tag is renamed only while a renamed start tag of the same name is open.
- Nothing is renamed in `svg` or `math`: from a start tag that is not self-closed and has a later
  end tag, to that end tag, or to `</p>`, `</br>`, a start tag that leaves foreign content or a
  `font` with `color`, `face` or `size`. These do not leave it while `desc`, `foreignObject` or
  `title` (in `svg`), or `annotation-xml`, `mi`, `mn`, `mo`, `ms` or `mtext` (in `math`), is open.
  After an unended `svg` or `math` blocks are renamed, and a `style` or `script` that is self-closed
  or has no end tag does not stop the renaming.
~~~

New:

~~~text
- The block tags that `sanitize_feed` would remove (`util::sanitize::UNWRAPPED_BLOCKS`) are kept by
  FR-003 and give a newline like those above, so they separate words too (#784, #804). What is a tag
  is decided by the HTML parser that sanitizes, not by `fprs`, and end tags that the source omits are
  written out. A lookalike such as `<Address>` inside a value that is real markup therefore leaves a
  line break.
- As in `sanitize_feed`, content that stays inside an unclosed `svg` or `math` is hidden:
  `<svg><section>a</section>` shows nothing.
~~~

### Section 9

Old:

~~~text
- Known limits of the block renaming (FR-010), all without safety effect (#804):
  - words still join in a value without any end tag (`a<section>b<br>c`,
    `<section class="x">a<section class="y">b`, `<br>intro<center>body`);
  - unclosed inner blocks add up once all are `div`: `<article><section>w</article>` repeated 101
    times exceeds the nesting limit, and the value is shown escaped, with its tags;
  - a stray end tag of the same name as an open block is renamed and can close a real `div`;
  - an end tag other than `</p>` and `</br>` that closes an HTML element around `svg` or `math` is
    not followed, so blocks after it stay unrenamed up to `</svg>`
    (`<div><svg></div><section>a</section><section>b</section></svg>` gives `ab`);
  - `</plaintext>` is read as ending `plaintext`, so a block tag after it is renamed although it is
    shown as text;
  - `<article>a<svg><style></article> tail</style>` shows only `a`: the `style` content is skipped
    as raw text, so `</article>` is not renamed.
- Some conditions of the renaming are not pinned by a test, and its time bounds use the wall clock
  (#805).
~~~

New:

~~~text
- A value that sanitizing writes with more tags than `strip_tags` accepts (about 2500 repeated
  unclosed blocks) is shown with its tags (#809).
~~~

## Deviations

- `fprs show` shows nothing of blocks inside an unclosed `svg` or `math`, as `sanitize_feed` does (user-approved; two `acceptance_cli_792` expectations changed).
