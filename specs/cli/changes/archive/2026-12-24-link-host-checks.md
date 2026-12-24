---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[cli/spec]]"
---

# Delta: link-host-checks (cli)

> [!info]
> Merged into the spec.

## MODIFIED

### FR-016

Old:

~~~text
### FR-016: Printed links

THE SYSTEM SHALL print `link` and `href` as follows, after removing the characters of FR-010, tabs,
newlines and outer spaces:

| Value | Printed as |
|-------|------------|
| `http:` or `https:` URL | The parser's spelling (IDN as punycode, a bare host gets a trailing slash), escaped, and only when `http::validate_url` accepts both the URL and the printed string with the same host |
| Scheme-relative (`//host`) | Checked as both `http:` and `https:`, printed without the scheme; the `http:` spelling when it keeps an explicit port, so `:443` and `:80` survive (#776) |
| Anything else with a backslash | `null` |
| `scheme://` or `ftp:` link, also wrapped in `feed:` | Escaped as written, only when `http::validate_url` accepts its host (#775) |
| Anything else | Escaped as written |

The host check of other schemes covers `scheme://`, `ftp:` and `feed:`-wrapped forms of those.

Escaping percent-encodes whitespace, `'`, `"`, `` ` ``, `$`, `\`, U+200C, U+200D, U+FE0E and U+FE0F.
`null` also stands for an absent or empty value, a web link that is invalid or names a local,
private or reserved host, and a printed form over 2048 bytes.

**Priority**: must
~~~

New:

~~~text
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
~~~

## ADDED

Two rows in the Edge Cases table: refused hosts written without `//`, and the bare `mailto:`
exception.

## Deviations

- A bare `mailto:`, `tel:`, `magnet:` or `file:` address at a local host is printed, although a
  client could read it as that host.
- Links that name no host are also `null` when the text after the scheme is not a valid host and
  port (`sip:` with a port and parameters, `skype:a:b?chat`).
