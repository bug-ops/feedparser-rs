---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: ssrf-proofs-cli-links (cli)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## ADDED

### FR-016: Printed links

THE SYSTEM SHALL print `link` and `href` as follows, after removing the characters of FR-010, tabs,
newlines and outer spaces:

| Value | Printed as |
|-------|------------|
| `http:` or `https:` URL | The parser's spelling (IDN as punycode, a bare host gets a trailing slash), escaped, and only when `http::validate_url` accepts both the URL and the printed string with the same host |
| Scheme-relative (`//host`) | Checked as `https:` and printed without the scheme |
| Anything else with a backslash | `null` |
| Anything else | Escaped as written |

Escaping percent-encodes whitespace, `'`, `"`, `` ` ``, `$`, `\`, U+200C, U+200D, U+FE0E and U+FE0F.
`null` also stands for an absent or empty value, a web link that is invalid or names a local,
private or reserved host, and a printed form over 2048 bytes.

**Priority**: must

## MODIFIED

### FR-005 (links)

Old:

~~~text
| `title`, `link` | Feed title (plain text, FR-010) and link |
~~~

New:

~~~text
| `title`, `link` | Feed title (plain text, FR-010) and link (FR-016) |
~~~

### FR-009 (link cap)

Old:

~~~text
| `link`, `href` | 2048 bytes | `null` |
~~~

New:

~~~text
| `link`, `href` | 2048 bytes of the printed form | `null` |
~~~

### FR-010 (invisible characters)

Old:

~~~text
- C0 and C1 control characters (except newline and tab) and bidirectional overrides are removed
  from all output strings.
~~~

New:

~~~text
- C0 and C1 control characters (except newline and tab) are removed from the feed and server
  strings, as are invisible characters: bidirectional controls, tag characters, zero-width and
  filler characters, variation selectors. U+200C, U+200D, U+FE0E and U+FE0F are kept, since
  Persian, Indic scripts and emoji need them. U+2028 and U+2029 become newlines.
~~~

### FR-012 (write failure)

Old:

~~~text
`FeedError` and `FetchError` are `#[non_exhaustive]`, so both matches need a fallback arm.
~~~

New:

~~~text
`FeedError` and `FetchError` are `#[non_exhaustive]`, so both matches need a fallback arm.

WHEN writing stdout fails for a reason other than a closed pipe THE SYSTEM SHALL report it on
stderr and exit 1; the document may then be missing or cut short. A closed pipe keeps the exit
status.
~~~

### FR-015

Old:

~~~text
WHEN the crate is first released THE SYSTEM SHALL be installable with `cargo install
feedparser-rs-cli`, published after `feedparser-rs` at the workspace version. Prebuilt release
archives usable by `cargo binstall` follow once the output contract is stable.

**Priority**: should
~~~

New:

~~~text
WHEN the crate is first released THE SYSTEM SHALL be installable with `cargo install
feedparser-rs-cli` at the workspace version. The first crates.io publication is done by hand with a
token, after the core crate of the same version, because trusted publishing cannot create a crate;
`release.yml` keeps one publish step for the core and then the CLI. The first release of the CLI
is 0.9.0, together with the core, after #748, #759 and #760 are merged; it is not published before. Prebuilt release archives usable
by `cargo binstall` follow once the output contract is stable.

**Priority**: should
~~~

### Edge case: relative links

Old:

~~~text
| Relative links | Resolved only against `xml:base` and what the parser derives from the document; neither the request URL nor a file path is a base, so links can stay relative |
~~~

New:

~~~text
| Relative links | A URL source gives a document base ([[http-fetching/spec]] FR-009), so links are absolute; files and stdin have none, so links can stay relative |
~~~

### Section 9

Old:

~~~text
- [NEEDS CLARIFICATION: how the first crates.io publication of `feedparser-rs-cli` is done.
  Trusted publishing is configured per existing crate, so the first upload likely needs a manual
  token publish.]
- [NEEDS CLARIFICATION: which targets the later prebuilt archives cover.]
- [NEEDS CLARIFICATION: how users obtain the skill (copy from the repository, `npx skills add`, or
  a plugin).]
~~~

New:

~~~text
- [NEEDS CLARIFICATION: which targets the later prebuilt archives cover.]
- Skill distribution: the repository file only for now; other channels (`npx skills add`, a plugin)
  stay open.
- Words of adjacent blocks can join in `text` for markup outside the FR-010 list (#769).
- Schemed links other than `http(s)` are not host-checked (#775), and a scheme-relative link loses an
  explicit `:443` (#776).
- The `timeout` code and the exit 1 of a failed write have no end-to-end test (#774).
~~~

## Deviations

- End-to-end tests are in `tests/acceptance_cli.rs` and `tests/acceptance_cli_holdout.rs`, not `tests/cli.rs`.
- `codecov.yml`: the CLI path joins the `rust-core` flag instead of a flag of its own.
- Links are printed normalized and checked (FR-016), which the spec did not ask for.
