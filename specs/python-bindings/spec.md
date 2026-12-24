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

The PyPI package `feedparser-rs` (import `feedparser_rs`, Python 3.11 or newer) offers a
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
or `bytes` is parsed as content; an object with a `read` method is read (FR-011); other types raise
`TypeError`. `etag`, `modified` and
`user_agent` apply only to URLs. `parse_with_limits` also accepts `limits`. `str` content is
parsed as already decoded text ([[core-parsing/spec]] FR-016).

**Priority**: must

### FR-003

WHEN `ParserLimits(...)` is constructed THE SYSTEM SHALL accept every core limit (30 in all, including `max_geo_points`) as a
keyword-only argument (`ParserLimits(*, max_feed_size_bytes=None, max_entries=None, ...)`); an
omitted one takes the core default (`max_feed_size_bytes` 104857600, was 100000000). Each limit is
a read-only getter, and the static methods `strict()` and `permissive()` return the core profiles
(#633).

**Priority**: must

### FR-004

WHEN results are accessed THE SYSTEM SHALL support attributes, `[]`, `get`, and the deprecated
aliases of `types/compat.rs` (for example `channel`, `guid`, `description`, `modified`,
`date`). `d.items` is the mapping method (FR-012); the entries are `d.entries` or `d["items"]`
(breaking, #695). Entry and feed field names are parsed into the closed `EntryKey` / `FeedKey` enums
(`types/keys.rs`), which also give the `keys()` order and the alias targets.

**Priority**: must

### FR-005

WHEN a date field is read THE SYSTEM SHALL return the raw feed string for `published`,
`updated`, `created`, and a UTC `time.struct_time` for the `*_parsed` fields.

**Priority**: must

### FR-006

WHEN the core returns an error THE SYSTEM SHALL raise `ValueError` for XML, format and encoding errors, and `RuntimeError` for I/O and unknown errors. A fetch failure raises
`FetchError` (a `RuntimeError` subclass, so existing handlers keep working) or one of its
subclasses: `HTTPStatusError` (`status`, `url`), `BlockedAddressError`, `TooManyRedirectsError`,
`BodyTooLargeError` (`limit`), `InvalidHeaderError`, `InvalidURLError`, `TransportError`
(`is_timeout`). `status` and `url` default to `None` on the base class; all classes are exported
from `feedparser_rs` ([[http-fetching/spec]] FR-008, #634).

**Priority**: must

### FR-007

WHEN `json_extensions` is read THE SYSTEM SHALL return native Python values, on feed, entry,
`Person`, `Link` and `Enclosure` (sanitized like feed and entry). `keys()` of `Person`, `Link` and
`Enclosure` always lists `json_extensions` last (behaviour change); `values()` and `items()`
return Python objects (#659). One `Person`, `Link` or `Enclosure` object returns the same dict on every
access, so changes to it persist on that object (#674). `copy.copy` of the object shares that dict,
whether it was read before the copy or not; `deepcopy` gives an independent one (#781).

**Priority**: should

### FR-008

WHEN a non-URL source exceeds `max_feed_size_bytes` THE SYSTEM SHALL raise `ValueError`
("...exceeds maximum...") before copying it: a `str` longer in code points than the limit, or any
other sized object whose `len()` exceeds it. The message does not state the actual size. `str` and `bytes` are borrowed, and the core checks
their byte length. URL strings are not subject to this check.

**Priority**: must

### FR-009

WHEN `parse*` or `parse_url*` calls into the core THE SYSTEM SHALL release the GIL for the whole
core call (`py.detach`); conversion to Python objects and error mapping run after re-attaching,
so other threads keep running while a feed is parsed or fetched (#630).

**Priority**: must

### FR-010

WHEN an entry has an image THE SYSTEM SHALL expose `entry.image` (`PyImage`, key `image`) and
`entry.get("image")`. `PyImage.__eq__` equals a `dict` of its non-empty fields (so `== {"href": ...}`
holds), which makes `PyImage` unhashable. `keys()` lists `image` only when the entry has one (#635).

`links` is a key of an image in `[]`, `in`, `get`, `keys()`, `values()` and `items()`, holding the
cached objects of `image.links` (FR-016); `__eq__` ignores it. So `dict(image)` holds `Link` objects,
which `json.dumps` cannot serialize (#782).

**Priority**: must

### FR-011

WHEN `source` has a `read` method and is not `str` or a byte buffer THE SYSTEM SHALL read it in
chunks to the end and parse the result: `bytes` chunks as bytes, `str` chunks as decoded document
text, never as a URL. A `read` that takes no size is called once. Reading stops with the oversize
`ValueError` once more than `max_feed_size_bytes` was returned; chunks of mixed or other types raise
`TypeError`; errors of `read` propagate; the object is not closed. The result of a non-blocking
stream that returns `None` is undefined (#708).

**Priority**: must

### FR-012

WHEN a `FeedParserDict`, `FeedMeta` or `Entry` is used as a mapping THE SYSTEM SHALL offer
`keys()`, `values()`, `items()`, iteration and `len` over the canonical field names whose value is
not `None`, and `key in x` true exactly when `x.get(key)` returns a value, aliases included; a
non-`str` key is not contained and raises nothing (#695).

**Priority**: must

### FR-013

WHEN a `FeedParserDict`, `FeedMeta` or `Entry` is pickled, copied or deep-copied THE SYSTEM SHALL
restore an equal object of the same type. The pickled state is readable only by the package version
that wrote it (#707).

The same holds for every nested result class the getters return (links, people, tags, content,
media, iTunes, podcast and the others; 43 classes), through one restorer `_restore_nested` over a
closed set of class kinds (#725). `Link`, `Person` and `Enclosure` carry their `json_extensions`
dict only if it was built. An unknown kind, bad state or a dict given to a class without
extensions raises `ValueError`.

**Priority**: should

### FR-014

WHEN the module is imported on free-threaded CPython THE SYSTEM SHALL leave the GIL disabled
(`gil_used = false`) and allow concurrent parsing (#691).

**Priority**: should

### FR-015

WHEN the Python tests run THE SYSTEM SHALL compare `feedparser_rs` with a pinned Python
`feedparser` (6.0.14) over the XML workspace fixtures and `tests/corpus`, failing on a difference
that is not listed with a reason and on a listed difference that no longer occurs (#715).

**Priority**: should

### FR-016

WHEN `links`, `authors`, `contributors`, `enclosures`, `source`, `image`, `where`,
`thr_in-reply-to`, `media_rating` or a `*_detail` object of one `Entry` or `FeedMeta`, or the `links`
of a `Source` or `Image`, is read, as an attribute or by key, THE SYSTEM SHALL build the object on
first access and return the same one afterwards (a list getter returns a new list of them), so
changes persist on that parent and survive pickle and `deepcopy`; `copy.copy` of an `Entry`,
`FeedMeta`, `Source` or `Image` shares them, whether read before or not (#690, #764). Immutable
objects (`*_detail` text, generator, `media_rating`) are rebuilt after unpickling. The pickle format
of results, feeds, entries, sources and images changed with #764: such pickles of 0.8.0 do not load.

**Priority**: should

## 4. Non-Functional Requirements

### NFR-USE-001

The package ships `py.typed`.

### NFR-MNT-001

The crate inherits the workspace lints and is linted by workspace clippy in CI; its suppressions
are `#[expect(.., reason = "..")]`.

### NFR-POR-001

Python 3.11 to 3.15 is supported (`requires-python >= 3.11`, classifiers, CI). The crate enables PyO3
`abi3-py311`, and the release builds one `cp311-abi3` wheel per platform (#678, #679), plus
version-specific `cp314t` and `cp315t` wheels for free-threaded CPython, which cannot load the
stable ABI wheel (#691). CI tests 3.14t and 3.15t on Linux. The maturin
configuration does not enable the
deprecated PyO3 `extension-module` feature (maturin sets the environment variable itself).

## 5. Data Model

Wrapper classes mirroring the core types (`src/types/`).

## 6. Edge Cases

| Scenario | Behaviour |
|----------|-----------|
| String that looks like a URL | Fetched, never parsed as content |
| `str` content whose XML declaration names another encoding | The label is ignored; `encoding` is `utf-8` |
| `str` content with lone surrogates | `UnicodeEncodeError` |
| Unknown key | `KeyError`; unknown attribute `AttributeError`; `get` returns the default |
| JSON integer outside signed 64-bit range | Converted to `float` |

## 7. Success Criteria

`pytest` suite in `crates/feedparser-rs-py/tests/`, including `test_acceptance_str_input.py`, `test_acceptance_630_gil.py`, `test_acceptance_633_limits.py`, `test_acceptance_634_fetch_errors.py` and `test_acceptance_635_entry_image.py` and `test_674_json_extensions_identity.py`, `test_691_free_threaded.py`, `test_695_contains_iter.py`,
`test_707_pickle.py`, `test_725_nested_pickle.py`, `test_725_unregistered_pickle.py`, `test_708_file_like.py`, `test_690_cached_children.py`, `test_764_cached_getters.py`,
`test_764_holdout.py`, `test_781_copy_json_extensions.py`, `test_782_image_links_key.py`,
`test_781_782_holdout.py` and `test_715_differential.py`, passes
in CI.

## 8. Agent Boundaries

### Always
- Expose new core fields here in the same change, or file a follow-up.

### Ask First
- Changing a signature or a returned type.

### Never
- Add parsing logic in the binding.

## 9. Known Discrepancies and Open Items

- `parse_url` accepts no `limits`; use `parse_url_with_limits`.
- `ParserLimits` is keyword-only: positional construction raises `TypeError`.
- No stub file lists signatures. [NEEDS CLARIFICATION: the exact attribute set of each wrapper is
  not enumerated here; the source is authoritative.]
- Release wheels built without `extension-module` were checked on macOS only; the release
  workflow builds the manylinux and Windows wheels without testing them. The release build jobs can
  be run before a tag ([[ci-tooling/spec]] FR-007).

## See Also

- [[MOC-specs]]
