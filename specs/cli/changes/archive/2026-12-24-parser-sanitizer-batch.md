---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: parser-sanitizer-batch (cli)

> [!info]
> Merged into the spec.

## MODIFIED

### FR-010 (block renaming)

Old:

~~~text
  touched only if it holds `</` followed by a letter (so lookalikes such as `List<Address>` stay), and
  tags between an opener of `iframe noembed noframes noscript plaintext textarea title xmp` and its
  end tag stay as written, since their content is shown as text.
~~~

New:

~~~text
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

### Success criteria

Old:

~~~text
`acceptance_cli_block_words_holdout.rs`; the exit 1
~~~

New:

~~~text
`acceptance_cli_block_words_holdout.rs`, `acceptance_cli_792.rs` and
  `acceptance_cli_792_holdout.rs`; the exit 1
~~~

### Section 9 (block renaming limits)

Old:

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

New:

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
