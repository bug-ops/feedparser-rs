---
aliases:
  - Python Bindings Plan
tags:
  - sdd
  - plan
  - python
created: 2026-12-01
status: permanent
related:
  - "[[python-bindings/spec]]"
---

# Technical Plan: Python Bindings

## 1. Architecture

PyO3 `cdylib` built with maturin; native module `feedparser_rs._feedparser_rs` re-exported by
`python/feedparser_rs/__init__.py`. `src/lib.rs` functions, `src/limits.rs`, `src/error.rs`,
`src/types/`
(`cached.rs`: child objects built once per parent;
`keys.rs`: macro-generated `EntryKey` and `FeedKey`, the single list for name parsing and
`keys()`; `dict.rs`: the `DictLike` mapping protocol). `src/source.rs` reads file-like objects and
`src/pickle.rs` restores pickled results from the core `serde` form.

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse`, `parse_with_limits` | `source` is `str`, `bytes`, another byte buffer or an object with a blocking `read` | `FeedParserDict` or an exception per FR-006 and FR-008; `UnicodeEncodeError` for lone surrogates | none |
| `parse_url`, `parse_url_with_limits` | `url` is `str` | Same | none |
| `keys`, `values`, `items`, `in`, `len`, iteration on result, feed, entry | none | Spec FR-012; no error for a non-`str` key | none |
| `pickle`, `copy`, `deepcopy` on result, feed, entry | none | Spec FR-013 | State written by another package version |
| `detect_format(source)` | `str` or `bytes` | Version string, empty if unknown | none |

## 3. Testing Strategy

`pytest` (`mise run test:python`), including `test_acceptance_545_keys.py`; one Rust unit-test
run on Linux in CI; workspace clippy (needs a Python interpreter).

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Crate excluded from workspace test, doc and coverage commands | Gaps unnoticed | Python tests in CI |
