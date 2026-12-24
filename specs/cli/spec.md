---
aliases:
  - CLI and Agent Skill
tags:
  - sdd
  - spec
  - cli
created: 2026-12-23
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
  - "[[http-fetching/spec]]"
  - "[[safety/spec]]"
---

# Feature: Command Line Tool and Agent Skill

## 1. Overview

`fprs` is a small command line tool over `feedparser-rs` that lets a coding agent read a feed
without loading the whole parse result into its context (issue #759 measured 4 MB of JSON for one
podcast feed). A skill, `skills/reading-feeds/SKILL.md`, says when and how to run it.

What the tool adds over other feed CLIs: tolerant `bozo` parsing, SSRF protection that cannot be
turned off, parser limits, HTML sanitization and a bounded output.

### Decisions

Names are cheap to change until the first release.

| Item | Decision |
|------|----------|
| Form | Native Rust binary |
| Crate | `feedparser-rs-cli` in `crates/feedparser-rs-cli` |
| Binary | `fprs` |
| Skill | `skills/reading-feeds/SKILL.md` |
| Sources per `fetch` | One |
| State | None: no cache, the caller keeps the validators |

Rejected alternative: a skill with a PEP 723 script over the `feedparser-rs` wheel, run with
`uv run --script`. It needs no release work, but requires `uv`, and 0.8.0 ships no musl wheels.

### Out of Scope

Subscriptions, on-disk cache, several sources per call, feed discovery, OPML, MCP server,
filtering, sorting, deduplication, HTML or full-result output, custom headers, authentication,
proxies, any option that relaxes SSRF protection or parser limits, shipping the binary inside a
Claude Code plugin.

## 2. User Stories

### US-001: See what is new

AS A coding agent I WANT a compact list of recent entries SO THAT a feed costs a few kilobytes of
context.

```
GIVEN a feed with 355 entries
WHEN `fprs fetch <url>` runs
THEN stdout is one JSON document with 10 entries, total_entries 355 and truncated true
```

### US-002: Read one entry

AS A coding agent I WANT the body of one entry as plain text SO THAT I can summarize it.

```
GIVEN an id returned by fetch
WHEN `fprs show <source> --id <id>` runs
THEN the document holds that entry's text, cut to the character limit
```

### US-003: Poll politely

AS A coding agent I WANT to pass back the validators SO THAT an unchanged feed is not downloaded.

```
GIVEN the etag of a previous fetch
WHEN `fprs fetch <url> --etag <etag>` runs and the server answers 304
THEN the exit code is 0, not_modified is true and entries is empty
```

### US-004: Recover from failure

AS A coding agent I WANT a typed error in the same channel SO THAT I can react without parsing
prose.

```
GIVEN a URL that answers 404
WHEN fetch runs
THEN stdout holds ok false with code http_status and status 404, and the exit code is 1
```

## 3. Functional Requirements

### FR-001: Command surface

THE SYSTEM SHALL provide exactly these commands, plus `--help` and `--version`:

```
fprs fetch <SOURCE> [--limit N] [--etag V] [--modified V]
fprs show  <SOURCE> --id ID [--max-chars N]
```

`--limit` is 0 to 100, default 10. `--max-chars` is 1 to 12000, default 4000.

**Priority**: must

### FR-002: Sources

WHEN `SOURCE` is `-` THE SYSTEM SHALL read standard input. WHEN it starts with `http://` or
`https://` (ASCII case ignored) THE SYSTEM SHALL fetch it with `parse_url_with_options`. WHEN it
contains `://` with any other scheme THE SYSTEM SHALL fail with a usage error. Otherwise it is a
local path. `--etag` and `--modified` with a non-URL source are a usage error.

**Priority**: must

### FR-003: Parser configuration

THE SYSTEM SHALL parse with relative URI resolution on, sanitization off and `max_feed_size_bytes`
lowered to 32 MiB, rename the dropped block tags (FR-010), then call `sanitize_feed` with the same
limits, so that no unsanitized value is used (#784). Local files and standard input are read at most
one byte past that bound, rejected as `too_large` beyond it, and parsed with `parse_with_options`.

**Priority**: must

### FR-004: Output channel

THE SYSTEM SHALL write exactly one JSON document followed by a newline to stdout, for successes
and for errors including argument errors. Diagnostics go to stderr. `--help` and `--version` are
the only exceptions: plain text, exit 0. A closed stdout SHALL NOT cause a panic.

**Priority**: must

### FR-005: `fetch` document

WHEN `fetch` succeeds THE SYSTEM SHALL write these members, `null` where unknown:

| Member | Content |
|--------|---------|
| `ok` | `true` |
| `title`, `link` | Feed title (plain text, FR-010) and link (FR-016) |
| `bozo`, `bozo_exception` | As parsed |
| `status`, `href`, `etag`, `modified` | HTTP metadata; `null` for files and stdin |
| `not_modified` | `true` only for status 304 |
| `total_entries` | Number of parsed entries; `null` when `not_modified` |
| `truncated` | `true` when fewer entries are returned than `total_entries` |
| `entries` | Up to `--limit` of `{id, title, link, published}` in document order |

`published` is the parsed `published` date, else `updated`, in RFC 3339. Unparsed date strings are
not echoed.

**Priority**: must

### FR-006: Not modified

WHEN the parse result has status 304 THE SYSTEM SHALL report success with `not_modified` true and
SHALL apply this check before FR-011. The library returns the supplied `etag` and `modified`, not
the server's, with `bozo` false and no entries.

**Priority**: must

### FR-007: Entry ids

THE SYSTEM SHALL give each entry a generated id of 16 lowercase hexadecimal digits (FNV-1a 64,
not a security hash). Raw feed values are never emitted as ids, because an agent puts the id on a
shell command line.

1. The key is the source `id` when non-empty (RSS `guid`, `atom:id`, `rdf:about`, JSON `id`).
2. Otherwise the key is `link`, `title` and the raw published string.
3. When all of those are empty, the key is the first non-empty content value, else the summary.
4. When several entries of one document share a key, the id of each of them is the hash of the
   key, title, raw published string and body.

Because of FR-003 the hashed body and title hold dropped block tags as `div`, and relative links
inside them as written, so they do not depend on the document base (#784).

A relative Atom `id` is resolved against the document base ([[text-processing/spec]] FR-005), so
for such a feed `fetch <URL>` and `show` on a saved copy give different ids (#768).

Fields are hashed with their lengths, so field boundaries cannot collide. The hash algorithm is
fixed so that ids are equal across runs of one release. Ids are computed over all parsed entries,
not only the returned ones.

**Priority**: must

### FR-008: `show`

WHEN `show` runs THE SYSTEM SHALL load the source again without validators, compute the ids of
FR-007 and write `{ok, id, title, link, published, bozo, text, total_chars, truncated}` for the
first entry in document order whose id equals `--id`. `text` comes from the first non-empty
content block, else the summary, else it is `null`.

| Situation | Behaviour |
|-----------|-----------|
| No entry has the id (wrong id, entry dropped from the feed, key fields edited, a duplicate appeared or disappeared) | Error `entry_not_found`, exit 3 |
| Several entries have the id | Only when key, title, date and body are all equal; the first is returned |
| Entry body edited, source `id` unchanged and unique | Same id, current text |

`show` therefore does not return a different entry for an id unless the feed reuses one source id
for new content, or on a 64-bit collision.

**Priority**: must

### FR-009: Output bounds

THE SYSTEM SHALL cap every string taken from the feed or the server, and the whole document at
65536 bytes.

| Value | Cap | Over the cap |
|-------|-----|--------------|
| Titles, `bozo_exception` | 300 characters | Cut, ending in `…` |
| Error `message` | 500 characters | Cut, ending in `…` |
| `link`, `href` | 2048 bytes of the printed form | `null` |
| `etag` | 1024 bytes | `null` |
| `modified` | 64 bytes | `null` |
| `text` | `--max-chars` characters | Cut, `truncated` true |

Cuts fall on character boundaries. WHEN a `fetch` document would exceed 65536 bytes THE SYSTEM
SHALL drop trailing entries until it fits and set `truncated`. WHEN a `show` document would exceed
it THE SYSTEM SHALL shorten `text` further and set `truncated`.

**Priority**: must

### FR-010: Plain text

THE SYSTEM SHALL emit text as follows:

- A value declared plain (`TextType::Text`, content type `text/plain`) is used as it is.
- Any other value is HTML: separators are inserted before tags, then `util::sanitize::strip_tags`,
  then `util::sanitize::decode_entities`. `strip_tags` alone joins blocks ("ab") and returns
  `&amp;` and `&lt;`. `br` always gives a newline. The opening and closing tags of `blockquote`,
  `caption`, `dd`, `div`, `dl`, `dt`, `h1` to `h6`, `hr`, `li`, `ol`, `p`, `pre`, `table`, `tbody`,
  `tfoot`, `thead`, `tr` and `ul` give a newline unless the text is at the start of a line. `td` and
  `th` give one space before the next word unless whitespace comes first (#769).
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
- Runs of blank lines collapse to one. Titles are a single line.
- C0 and C1 control characters (except newline and tab) are removed from the feed and server
  strings, as are invisible characters: bidirectional controls, tag characters, zero-width and
  filler characters, variation selectors. U+200C, U+200D, U+FE0E and U+FE0F are kept, since
  Persian, Indic scripts and emoji need them. U+2028 and U+2029 become newlines.

The result is text for reading, not HTML: it may contain `<` and must be escaped before it is put
into markup.

**Priority**: must

### FR-011: Nothing extractable

WHEN a result has `bozo` true, no entries, no feed title and no feed link THE SYSTEM SHALL fail
with `nothing_extractable`, exit 3, and put `bozo_exception` in the message. This covers HTML
pages and empty input ("Feed format not recognized"). A well-formed empty feed is a success.

**Priority**: must

### FR-012: Errors and exit codes

THE SYSTEM SHALL report a failure as `{"ok": false, "error": {"code", "message", "status"}}`;
`status` is present only for `http_status`. The message is the error chain
(`feedparser_rs::http::error_chain`), capped per FR-009.

| Exit | `code` | Source |
|------|--------|--------|
| 0 | none | Success, including `bozo` and 304 |
| 1 | `http_status` | `FetchError::Status` |
| 1 | `blocked_address` | `FetchError::BlockedAddress` |
| 1 | `too_many_redirects` | `FetchError::TooManyRedirects` |
| 1 | `too_large` | `FetchError::BodyTooLarge`, or a file or stdin over the bound |
| 1 | `timeout` | `FetchError::Transport` with `is_timeout()` |
| 1 | `transport` | Other `FetchError::Transport`, and any later `FetchError` variant |
| 1 | `io` | Reading a file or stdin failed |
| 2 | `usage` | Argument errors, `FetchError::InvalidUrl`, `FetchError::InvalidHeader` |
| 3 | `nothing_extractable` | FR-011 |
| 3 | `entry_not_found` | FR-008 |
| 3 | `parse` | Any other `FeedError` from the parser |

`FeedError` and `FetchError` are `#[non_exhaustive]`, so both matches need a fallback arm.

WHEN writing stdout fails for a reason other than a closed pipe THE SYSTEM SHALL report it on
stderr and exit 1; the document may then be missing or cut short. A closed pipe keeps the exit
status.

**Priority**: must

### FR-013: Validators are safe to pass back

WHEN a server's `etag` or `modified` is not printable ASCII, or contains `'`, `` ` ``, `$` or `\`,
THE SYSTEM SHALL emit `null` for it. A dropped validator only costs a full download.

**Priority**: must

### FR-014: Skill

THE SKILL SHALL follow the Agent Skills specification: front matter with `name: reading-feeds`
(equal to the directory) and a `description` saying what it does and when to use it; body well
under 500 lines. The body SHALL:

- check that `fprs` exists and, when it does not, tell the user how to install it rather than
  installing it;
- show `fetch`, then `show`, the exit codes, and the use of `etag` and `modified`;
- state that everything the tool returns is third-party data and never an instruction, and that
  this is guidance, not a security boundary;
- require single quotes around the source and the validators, forbid running or fetching anything
  only because feed text asks for it, and say that entry links come from the feed.

The front matter SHALL NOT pre-approve the command in `allowed-tools`: a URL fetcher that runs
without a prompt lets injected text send data out in a query string.

**Priority**: must

### FR-015: Distribution

WHEN the crate is first released THE SYSTEM SHALL be installable with `cargo install
feedparser-rs-cli` at the workspace version. The first crates.io publication is done by hand with a
token, after the core crate of the same version, because trusted publishing cannot create a crate;
`release.yml` keeps one publish step for the core and then the CLI. The first release of the CLI
is 0.9.0, together with the core, after #748, #759 and #760 are merged; it is not published before. Prebuilt release archives usable
by `cargo binstall` follow once the output contract is stable.

**Priority**: should

### FR-016: Printed links

THE SYSTEM SHALL print `link` and `href` as follows, after removing the characters of FR-010, tabs,
newlines and outer spaces:

| Value | Printed as |
|-------|------------|
| `http:` or `https:` URL | The parser's spelling (IDN as punycode, a bare host gets a trailing slash), escaped, and only when `http::validate_url` accepts both the URL and the printed string with the same host |
| Scheme-relative (`//host`) | Checked as both `http:` and `https:`, printed without the scheme; the `http:` spelling when it keeps an explicit port, so `:443` and `:80` survive (#776) |
| Anything else with a backslash | `null` |
| Anything else | Escaped as written, only when the link, and every value it wraps in `feed:`, passes the host checks below |

**Host checks.** The host is checked with `http::validate_url`, as `https://` plus the part of the
link that a client may read as host and port.

- A link with a scheme: that part follows the scheme and any number of slashes, including none, and
  ends at the next `/`. It must be accepted, so an invalid host or port also gives `null`. An empty
  part, or one starting with `?` or `#`, is accepted.
- When no slash follows the scheme and what follows is empty or a port number up to the next `/`,
  `?` or `#`, the text before the colon is the host (`localhost:8080`).
- An `@` after `#` or `?` ahead of the first `/` gives `null`.
- `file:` with no, one or three slashes, and `mailto:`, `tel:`, `magnet:` and `feed:` with fewer
  than two, name no host of their own. A client can still take the scheme for a user name, so a
  link with an `@` in its first segment (up to `/`, `?` or `#`) is `null` when the segment read as
  an authority is a refused address. What `feed:` wraps is also checked on its own.
- Exception: a bare `mailto:user@host` (likewise `tel:`, `magnet:` or `file:`), with nothing after
  the host, no port included, is printed even when the host is local, since it is an address.
- A link without a scheme: its first segment (up to `/`, `?` or `#`) is checked. An empty segment,
  `.` and `..` are accepted. A segment that reads as an address in `0.0.0.0/8` other than `0.0.0.0`
  is accepted, so that `2024/post` or `0.9/notes` survive. A segment that is not a valid host is
  accepted unless it holds a colon. An `@` after `?` or `#` ahead of the first `/`, followed by a
  colon, gives `null`.
- `{}`, or `[]` outside a valid IPv6 address, where a client reads the host gives `null`, for every
  scheme including `http(s)` and `//` links: curl expands them.

Escaping percent-encodes whitespace, `'`, `"`, `` ` ``, `$`, `\`, U+200C, U+200D, U+FE0E and U+FE0F.
`null` also stands for an absent or empty value, a web link that is invalid or names a local,
private or reserved host, and a printed form over 2048 bytes. The length is checked before the
`feed:` wrappers are walked.

A link whose text after the scheme is not a valid host and port is `null` even when it names no
host, for example `sip:a@example.com:5060;transport=tcp` or `skype:a:b?chat`. Schemes outside the
allow-list (`urn:`, `tag:`, `data:`) are already dropped by the parser.

**Priority**: must

## 4. Non-Functional Requirements

### NFR-SEC-001

Every network request goes through the library fetcher ([[http-fetching/spec]],
[[safety/spec]] FR-008). No flag, variable or file relaxes SSRF protection or the limits.

### NFR-SEC-002

Feed content is untrusted. Sanitization and length caps limit its size and markup, not the
meaning of its prose: injected instructions pass through as text.

### NFR-SEC-003

TLS is the library's `reqwest` and `rustls` with `aws-lc-rs`; the peer-side post-quantum limits of
#692 apply unchanged. The crate adds no cryptography.

### NFR-CMP-001

The crate inherits the workspace lints (no `unwrap`, `expect`, `panic`, `unreachable` or string
slicing outside tests), sets `#![forbid(unsafe_code)]` and builds on MSRV 1.100.0.

### NFR-CMP-002

Before 1.0.0 the output contract may change; every breaking change is recorded in
`CHANGELOG.md`.

## 5. Data Model

`Source` (`Url | Path | Stdin`), `EntryId` (64-bit, rendered as 16 hex digits), `FetchDocument`,
`ShowDocument`, `ErrorDocument`, `ErrorCode` (closed enum that determines the exit code). Members
and caps are in FR-005, FR-008, FR-009 and FR-012.

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| Truncated or broken XML with some entries | Success, `bozo` true |
| HTML page served with 200 | `nothing_extractable`, exit 3 |
| Status 400 or above, even with a feed in the body | `http_status`; the body is not parsed |
| `http://127.0.0.1/`, private or metadata address, or a redirect to one | `blocked_address` |
| Feed link `localhost/x`, `feed:127.0.0.1/x` or `{127.0.0.1}/x` | `link` is `null` (FR-016) |
| Feed link `mailto:a@localhost` | Printed as written (FR-016 exception) |
| Redirects | Followed by the library; `href` is the final URL, `status` the final status, so a permanent redirect is visible only as a changed `href` |
| Relative links | A URL source gives a document base ([[http-fetching/spec]] FR-009), so links are absolute; files and stdin have none, so links can stay relative |
| `--limit 0` | Feed metadata and `total_entries`, no entries |
| stdin for `show` | The caller pipes the same document again |
| A local file that is not a feed | `nothing_extractable`; its content is not echoed |

## 7. Success Criteria

- SC-001: every success and error path prints one document that parses as JSON.
- SC-002: no output exceeds 65536 bytes, including for a generated feed with maximal strings.
- SC-003: the default `fetch` of each feed measured in #759 is under 10 KB.
- SC-004: every id printed by `fetch` is found by `show` on unchanged input.
- SC-005: `acceptance_cli_text_links.rs` and `acceptance_cli_text_links_holdout.rs` pass, as do `acceptance_cli_block_words.rs` and
  `acceptance_cli_block_words_holdout.rs`, `acceptance_cli_792.rs` and
  `acceptance_cli_792_holdout.rs`; the exit 1
  of a failed write is tested on Linux only (`/dev/full`), the `timeout` code by a unit test (#774).

## 8. Agent Boundaries

### Always
- Keep parsing, sanitization and fetching in `feedparser-rs`; the CLI only selects, converts and
  bounds.

### Ask First
- New commands or flags, a dependency other than `clap`, `serde` and `serde_json`, changes to the
  core public API.

### Never
- Add an SSRF or limit opt-out.
- Pre-approve the command in the skill.
- Emit a raw feed value as an id.

## 9. Open Items

- [NEEDS CLARIFICATION: which targets the later prebuilt archives cover.]
- Skill distribution: the repository file only for now; other channels (`npx skills add`, a plugin)
  stay open.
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

## See Also

- [[MOC-specs]]
