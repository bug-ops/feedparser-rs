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
(`keys.rs`: macro-generated `EntryKey` and `FeedKey`, the single list for name parsing and
`keys()`).

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse`, `parse_with_limits` | `source` is `str`, `bytes` or another byte buffer | `FeedParserDict` or an exception per FR-006 and FR-008; `UnicodeEncodeError` for lone surrogates | none |
| `parse_url`, `parse_url_with_limits` | `url` is `str` | Same | none |
| `detect_format(source)` | `str` or `bytes` | Version string, empty if unknown | none |

## 3. Testing Strategy

`pytest` (`cargo make test-python`), including `test_acceptance_545_keys.py`; one Rust unit-test
run on Linux in CI; workspace clippy (needs a Python interpreter).

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Crate excluded from workspace test, doc and coverage commands | Gaps unnoticed | Python tests in CI |
