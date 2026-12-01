---
aliases:
  - Text Processing Plan
tags:
  - sdd
  - plan
  - encoding
created: 2026-12-01
status: permanent
related:
  - "[[text-processing/spec]]"
---

# Technical Plan: Encoding, Dates, Text and URL Resolution

## 1. Architecture

`util/encoding.rs`, `util/date.rs`, `util/text.rs`, `util/base_url.rs`; public through
`feedparser_rs::util`.

## 2. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse_date(s)` | none | `Some(Timestamp)` or `None` | none |
| `detect_encoding(data)` | none | Encoding name, default `UTF-8` | none |
| `detect_encoding_with_hint(data, ct)` | none | BOM, then header, then declaration | panic on some non-ASCII input (#540) |
| `convert_to_utf8(data, name)` | none | `Err` if decoding had errors; unknown labels treated as UTF-8 | none |
| `detect_and_convert(data)` | none | Text and encoding name, or `Err` | none |
| `extract_charset_from_content_type(ct)` | none | Canonical name or `None` | panic on some non-ASCII input (#540) |
| `resolve_url`, `combine_bases` | none | Input returned unchanged when it cannot be resolved | none |
| `BaseUrlContext::resolve_safe(href)` | none | See [[safety/spec]] | none |

## 3. Testing Strategy

Unit tests and the integration files in [[text-processing/spec]].

## 4. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Whole input transcoded before the size check | Extra memory for oversized input | Check size before conversion |
