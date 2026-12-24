---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: unclosed-text-urls-batch (cli)

> [!info]
> Merged into the spec. Change set: #769, #774, #775, #776, #768.

## MODIFIED

### FR-007

Old:

~~~text
Fields are hashed with their lengths,
~~~

New:

~~~text
A relative Atom `id` is resolved against the document base ([[text-processing/spec]] FR-005), so
for such a feed `fetch <URL>` and `show` on a saved copy give different ids (#768).

Fields are hashed with their lengths,
~~~

### FR-010

Old:

~~~text
- Any other value is HTML: a newline is inserted at `br` and at the ends of block elements (`p`,
  `div`, `li`, `tr`, headings, `blockquote`, `pre`), then `util::sanitize::strip_tags`, then
  `util::sanitize::decode_entities`. `strip_tags` alone joins blocks ("ab") and returns
  `&amp;` and `&lt;`.
~~~

New:

~~~text
- Any other value is HTML: separators are inserted before tags, then `util::sanitize::strip_tags`,
  then `util::sanitize::decode_entities`. `strip_tags` alone joins blocks ("ab") and returns
  `&amp;` and `&lt;`. `br` always gives a newline. The opening and closing tags of `blockquote`,
  `caption`, `dd`, `div`, `dl`, `dt`, `h1` to `h6`, `hr`, `li`, `ol`, `p`, `pre`, `table`, `tbody`,
  `tfoot`, `thead`, `tr` and `ul` give a newline unless the text is at the start of a line. `td` and
  `th` give one space before the next word unless whitespace comes first (#769).
~~~

### FR-016

Old:

~~~text
| Scheme-relative (`//host`) | Checked as `https:` and printed without the scheme |
| Anything else with a backslash | `null` |
| Anything else | Escaped as written |
~~~

New:

~~~text
| Scheme-relative (`//host`) | Checked as both `http:` and `https:`, printed without the scheme; the `http:` spelling when it keeps an explicit port, so `:443` and `:80` survive (#776) |
| Anything else with a backslash | `null` |
| `scheme://` or `ftp:` link, also wrapped in `feed:` | Escaped as written, only when `http::validate_url` accepts its host (#775) |
| Anything else | Escaped as written |

The host check of other schemes covers `scheme://`, `ftp:` and `feed:`-wrapped forms of those.
~~~

### Section 9

Old:

~~~text
- Words of adjacent blocks can join in `text` for markup outside the FR-010 list (#769).
- Schemed links other than `http(s)` are not host-checked (#775), and a scheme-relative link loses an
  explicit `:443` (#776).
- The `timeout` code and the exit 1 of a failed write have no end-to-end test (#774).
~~~

New:

~~~text
- Words can still join in `text` at elements that core sanitizing strips before `fprs` reads the
  value (`section`, `article`, `figure`, `figcaption`, `address` and similar) (#784).
~~~

### Section 7

Old:

~~~text
- SC-004: every id printed by `fetch` is found by `show` on unchanged input.
~~~

New:

~~~text
- SC-004: every id printed by `fetch` is found by `show` on unchanged input.
- SC-005: `acceptance_cli_text_links.rs` and `acceptance_cli_text_links_holdout.rs` pass; the exit 1
  of a failed write is tested on Linux only (`/dev/full`), the `timeout` code by a unit test (#774).
~~~
