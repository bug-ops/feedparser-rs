---
aliases:
  - Python Bindings
tags:
  - sdd
  - spec
  - python
created: 2026-12-01
status: permanent
related:
  - "[[constitution]]"
  - "[[core-parsing/spec]]"
---

# Feature: Python Bindings

## 1. Overview

The PyPI package `feedparser-rs` (import `feedparser_rs`, Python 3.10 or newer) offers a
`feedparser`-style API over the core crate.

### Out of Scope

An async API; full coverage of every Python `feedparser` option.

## 2. User Stories

### US-001: Drop-in use

AS A Python developer I WANT `parse()` with attribute and dict access SO THAT existing
`feedparser` code needs few changes.

## 3. Functional Requirements

### FR-001

WHEN the module is imported THE SYSTEM SHALL export `parse`, `parse_with_limits`, `parse_url`,
`parse_url_with_limits`, `detect_format`, `ParserLimits`, `FeedParserDict` and `__version__`.

**Priority**: must

### FR-002

WHEN `parse(source, /, etag, modified, user_agent, sanitize_html=True, resolve_relative_uris=True)`
receives a `str` starting with `http://` or `https://` THE SYSTEM SHALL fetch it; any other `str`
or `bytes` is parsed as content; other types raise `TypeError`. `etag`, `modified` and
`user_agent` apply only to URLs. `parse_with_limits` also accepts `limits`.

**Priority**: must

### FR-003

WHEN `ParserLimits(...)` is constructed THE SYSTEM SHALL accept `max_feed_size_bytes`
(default 100000000), `max_entries`, `max_links_per_feed`, `max_links_per_entry`, `max_authors`,
`max_contributors`, `max_tags`, `max_content_blocks`, `max_enclosures`; all other limits take
core defaults.

**Priority**: must

### FR-004

WHEN results are accessed THE SYSTEM SHALL support attributes, `[]`, `get`, and the deprecated
aliases of `types/compat.rs` (for example `channel`, `items`, `guid`, `description`, `modified`,
`date`).

**Priority**: must

### FR-005

WHEN a date field is read THE SYSTEM SHALL return the raw feed string for `published`,
`updated`, `created`, and a UTC `time.struct_time` for the `*_parsed` fields.

**Priority**: must

### FR-006

WHEN the core returns an error THE SYSTEM SHALL raise `ValueError` for XML, format, encoding,
JSON and URL errors, and `RuntimeError` for I/O, HTTP and unknown errors.

**Priority**: must

### FR-007

WHEN `json_extensions` is read THE SYSTEM SHALL return native Python values.

**Priority**: should

## 4. Non-Functional Requirements

### NFR-USE-001

The package ships `py.typed`.

## 5. Data Model

Wrapper classes mirroring the core types (`src/types/`).

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| String that looks like a URL | Fetched, never parsed as content |
| Unknown key | `KeyError`; unknown attribute `AttributeError`; `get` returns the default |
| JSON integer outside signed 64-bit range | Converted to `float` |

## 7. Success Criteria

`pytest` suite in `crates/feedparser-rs-py/tests/` passes in CI.

## 8. Agent Boundaries

### Always
- Expose new core fields here in the same change, or file a follow-up.

### Ask First
- Changing a signature or a returned type.

### Never
- Add parsing logic in the binding.

## 9. Known Discrepancies and Open Items

- `parse_url` accepts no `limits`; use `parse_url_with_limits`.
- No stub file lists signatures. [NEEDS CLARIFICATION: the exact attribute set of each wrapper is
  not enumerated here; the source is authoritative.]
- The Python test suite was not run while writing this spec.
- #543, #545, #548, #549.

## See Also

- [[MOC-specs]]
