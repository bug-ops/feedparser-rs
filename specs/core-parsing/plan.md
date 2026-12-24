---
aliases:
  - Core Parsing Plan
tags:
  - sdd
  - plan
  - parser
created: 2026-12-01
status: permanent
related:
  - "[[core-parsing/spec]]"
  - "[[constitution]]"
---

# Technical Plan: Core Parsing

## 1. Architecture

```mermaid
graph TD
    P[parser/mod.rs parse_with_content_type] --> E[util/encoding]
    P --> D[parser/detect]
    D --> R[parser/rss]
    D --> R1[parser/rss10]
    D --> A[parser/atom]
    D --> J[parser/json]
    R --> C[parser/common]
    A --> C
    R1 --> C
    P --> U[util/url_scheme scrub_feed_urls]
    P --> S[util/sanitize sanitize_feed]
    R --> I[parser/item_ns]
    R1 --> I
    A --> I
```

| Decision | Choice | Rationale |
|----------|--------|-----------|
| XML reading | Streaming `quick-xml` events with reused buffers | Bounded memory, tolerant recovery |
| Routing | Crate-private `Detected` enum with a closed dialect enum per root kind | A root kind cannot carry another kind's version |
| Shared state | `XmlCtx` and `EntryCtx` in `parser/context.rs` | Keeps signatures under the argument limit |
| Channel `<image>` | One `read_image` in `parser/common.rs`, the fields of each format chosen by the `ImageFields` enum | RSS 1.0 and 2.0 share empty-element and base handling (#785) |
| Defect reporting | `XmlReader` (`parser/context.rs`) is the only way the XML parsers read events; it records unresolved entities, missing xhtml wrappers, over-deep text and recovered XML errors, and tracks element depth. Each parser applies them to `bozo` at the end (`report_defects`) | Skipped content and callers that only want the text cannot lose the signal |
| Child elements in text | `read_prose` keeps all descendant text, `read_text` stops collecting at the first child end tag; both consume the whole element | Prose stays complete, structured values are not glued |
| Sanitization | Post-parse pass | One place for all formats |
| Item namespaces | Closed `ElementNamespace` enum and one dispatch in `parser/item_ns.rs` | Support cannot drift between formats (#714) |
| Feed namespaces | `dispatch_feed_namespace` (`parser/feed_ns.rs`), the feed-level mirror of the item dispatch, over one `ElementNamespace` enum | Formats cannot drift at feed level (#723) |
| Recovery | Record bozo, skip to the closing tag | A broken field must not corrupt siblings |
| Opening events | `open_tag(event)` yields the element and `ElementForm::{Start, Empty}` | No second destructure or `unreachable!()` |

## 2. Project Structure

```
crates/feedparser-rs-core/src/
  lib.rs  error.rs  limits.rs  options.rs
  parser/{mod,detect,common,context,rss,rss10,atom,json,itunes,media,item_ns,feed_ns}.rs
  http/error.rs
  parser/json/{project,extensions}.rs
  types/{mod,feed,entry,common,generics,podcast,thread,version}.rs
  compat/mod.rs
```

## 3. Testing Strategy

Unit tests inside modules; integration tests in `crates/feedparser-rs-core/tests/`
(`integration_tests.rs`, `test_rss10.rs`, `test_rss_optional_elements.rs`,
`test_truncated_feeds.rs`, `test_adversarial_input.rs`, `test_parser_limits.rs`,
`guid_entity_tests.rs`, `test_entity_lang_empty_elements.rs`,
`test_nested_text_and_empty_values.rs`); fixtures in `tests/fixtures/`; fuzz targets in `fuzz/`
([[safety/spec]]).

## 4. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|------|---------------|----------------|---------------------|
| `parse(data)` | none | Same as `parse_with_options` with `ParseOptions::default()` | none |
| `parse_with_limits(data, limits)` | none | Defaults with the given limits | none |
| `parse_with_options(data, options)` | none | `Ok(ParsedFeed)`; `Err(InvalidFormat)` over the size limit, before decoding | none |
| `parse_str_with_options(text, options)` | none | Spec FR-016; `Err(InvalidFormat)` over the size limit; never panics | none |
| `parser::parse_with_content_type(data, content_type, options)` (crate-private) | none | As `parse_with_options`, which passes no content type; the header takes part in decoding | none |
| `parser::common::open_tag(event)` (crate-private) | none | `Some` exactly for `Start` and `Empty` events, with the matching `ElementForm` | none |
| `detect_format(data)` | none | A `FeedVersion`, `Unknown` if unrecognized; never fails; routes without validating | none |
| `compat::normalize_version(v)` | none | Equals `v.as_str()` | none |
| `compat::format_duration(s)` | none | `H:MM:SS` | none |
| `compat::is_valid_version(s)` | none | True exactly for the non-empty `FeedVersion::as_str()` values (kept in step by an exhaustive test) | none |

Public items also exported at the crate root: `FeedError`, `Result`, `ParseOptions`,
`ParserLimits`, `LimitError`, the data types, `parse_explicit`, `SyndicationMeta`,
`UpdatePeriod`, and with feature `http` `FeedHttpClient`, `FeedHttpResponse`, `parse_url*`.
Format-specific parser modules are private; only `detect_format`, the `parse*` functions and
`skip_element` leave `parser`.

## 5. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Very large `rss.rs` and `atom.rs` | Review cost, duplication | Keep helpers small |
| Behaviour differs between the three XML parsers | Inconsistent output | Specs state per-format support |
| Fuzz workflow is not a required check | A found crash may be merged | Review the fuzz job result |
