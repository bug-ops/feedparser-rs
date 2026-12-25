---
applyTo: "crates/feedparser-rs-core/src/parser/**"
---

# Parser Module Instructions

## Core Principles

### Tolerant Parsing is MANDATORY

**NEVER panic or return errors for malformed feeds.** The bozo pattern is the foundation of this project:

```rust
// ✅ CORRECT - Set bozo flag and continue
if let Err(e) = parse_item(reader, &mut buf) {
    feed.bozo = true;
    feed.bozo_exception = Some(e.to_string());
    // CONTINUE PARSING - don't return error
}

// ❌ WRONG - Never panic or abort parsing
if let Err(e) = parse_item(reader, &mut buf) {
    return Err(e); // NO! This breaks tolerance
}
```

XML syntax errors need no arm of their own: `XmlReader::read_event_into` returns an `Event`, not a `Result`. The reader recovers or records the error and sets `bozo` for the feed.

**Why?** Real-world feeds are often broken:
- Missing closing tags
- Invalid dates
- Malformed XML
- Wrong encoding declarations
- Mixed namespaces

Python feedparser handles all these gracefully. We must too.

## Function Length Rules

### CRITICAL: No function >100 lines

**When writing new parser code:**
1. Keep functions <50 lines (target)
2. Never exceed 100 lines (hard limit)
3. Extract inline parsing to separate functions

### Refactoring Pattern

`parse_channel` in `parser/rss.rs` is the reference: the loop stays small and delegates core elements to `parse_channel_standard`, `item` to `parse_channel_item`, and everything else to `dispatch_feed_namespace`. Do not propagate a field parse error with `?`, it would end the channel loop and lose the items that follow. Catch it, set `bozo` and drain the element, as `recover_channel_error` does.

## quick-xml Usage Patterns

### Reader Configuration

Parsers read through `XmlReader` (`parser/context.rs`); do not create a `quick_xml::Reader` for feed content (only format detection in `parser/detect.rs` does). It disables `check_end_names` and allows unmatched end tags and dangling `&`, so that malformed feeds are still read.

### Event Loop Pattern

- Reuse one buffer: `Vec::with_capacity(EVENT_BUFFER_CAPACITY)` and `buf.clear()` after each event.
- `read_event_into` returns an `Event`; stop on `Event::Eof`.
- Check the depth with `check_depth` for each opened element, and decrement it when the element closes. `read_text` and `skip_element` consume the end tag, so decrement after calling them.

## Format-Specific Rules

### RSS Parsers (`rss.rs`, `rss10.rs`)

1. **Version Detection**: RSS 0.9x, 1.0, 2.0 have different structures
   - RSS 2.0: `<rss version="2.0"><channel>...</channel></rss>`
   - RSS 1.0: `<rdf:RDF><channel>...</channel><item>...</item></rdf:RDF>` (items outside channel)
   - RSS 0.9x: `<rss version="0.91">` to `0.94`; a missing `version` attribute reports `rss`

2. **Date Formats**: Delegate to `util/date.rs::parse_date()`, which tries RFC 2822, RFC 3339 and other formats and returns `Option<jiff::Timestamp>`
   ```rust
   use crate::util::date::parse_date;

   let published = parse_date(date_str);
   ```

3. **Namespace Handling**: Extract iTunes, Dublin Core, Media RSS attributes
   - See [Namespace Detection](#namespace-detection)

### Atom Parser (`atom.rs`)

1. **Text Constructs**: Atom has three content types (`text`, `html`, `xhtml`), read by `parse_text_construct` in `atom.rs`

2. **Links**: Atom supports multiple link relations
   - `rel="alternate"` → main link
   - `rel="enclosure"` → media attachments
   - `rel="self"` → feed URL

3. **Dates**: Use ISO 8601/RFC 3339 parser first

### JSON Feed Parser (`json.rs`)

1. **Use serde_json**: Already structured, no XML complexity
2. **Version Detection**: Check `version` field ("https://jsonfeed.org/version/1", "https://jsonfeed.org/version/1.1")
3. **Bozo Pattern**: Set bozo for missing required fields (title, items)

## Depth Checking (DoS Protection)

Always check nesting depth to prevent stack overflow:

```rust
fn check_depth(current: usize, max: usize) -> Result<()> {
    if current > max {
        return Err(FeedError::InvalidFormat(format!(
            "XML nesting depth {current} exceeds maximum {max}"
        )));
    }
    Ok(())
}
```

## Namespace Detection

Never match a prefix by hand. Classify the element name with `parser/item_ns.rs::classify`, which resolves the prefix by the declarations in scope, and hand every element that is not core to the shared dispatch:

- item and entry children: `item_ns::dispatch_item_namespace`
- channel and feed children: `feed_ns::dispatch_feed_namespace`
- children of `media:*` and `itunes:category`: `item_ns::classify_nested`

```rust
let namespace = classify(qname, ATOM_NAMESPACES, reader);
let name = core_name(qname, &namespace); // empty for a prefixed name outside the format's namespace
```

A new namespace element goes into the dispatch once, so all formats read it alike.

## Text Extraction Pattern

Use `parser/common.rs::read_text(reader, buf, limits)`. It applies `max_text_length`, keeps an unresolvable entity as written (the reader marks the feed `bozo`) and returns a `String`. Do not write another text loop.

## Date Parsing Delegation

Never inline date parsing. Use `util/date.rs`:

```rust
use crate::util::date::parse_date;

// ✅ CORRECT
match parse_date(&text) {
    Some(dt) => entry.published = Some(dt),
    None if !text.is_empty() => {
        feed.bozo = true;
        feed.bozo_exception = Some("Invalid date format".to_string());
    }
    None => {} // Empty text, no error
}

// ❌ WRONG - Inline date parsing duplicates logic
let dt = text.parse::<jiff::Timestamp>().ok(); // Misses other formats
```

## Testing Requirements

Every parser function must have:
1. **Basic test**: Well-formed feed
2. **Malformed test**: Broken feed sets bozo but still parses
3. **Edge case tests**: Empty fields, missing required fields, excessive nesting

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rss20_valid() {
        let xml = include_str!("../../../tests/fixtures/rss/basic.xml");
        let feed = parse_rss20(xml.as_bytes()).unwrap();
        assert!(!feed.bozo);
        assert_eq!(feed.version, FeedVersion::Rss20);
    }

    #[test]
    fn test_rss20_malformed_sets_bozo() {
        let xml = b"<rss><channel><title>Test</channel></rss>"; // Missing </title>
        let feed = parse_rss20(xml).unwrap();
        assert!(feed.bozo);
        assert!(feed.bozo_exception.is_some());
        assert_eq!(feed.feed.title.as_deref(), Some("Test")); // Still extracted!
    }

    #[test]
    fn test_rss20_excessive_nesting() {
        let xml = b"<rss><channel><item><nested1><nested2>..."; // 100+ levels
        let result = parse_rss20(xml);
        assert!(result.is_err() || result.unwrap().bozo);
    }
}
```

## Performance Considerations

1. **Reuse buffers**: `Vec::with_capacity()` + `clear()`, not repeated allocations
2. **Avoid clones in hot paths**: Use references where possible
3. **Bounded collections**: Apply limits via `try_push_limited()` helper
4. **Early termination**: Stop parsing after `max_entries` reached (set bozo flag)

```rust
// ✅ GOOD - Reuse buffer
let mut buf = Vec::with_capacity(EVENT_BUFFER_CAPACITY);
loop {
    if matches!(reader.read_event_into(&mut buf), Event::Eof) {
        break;
    }
    // Process
    buf.clear(); // Reuse allocation
}

// ❌ BAD - Allocate every iteration
loop {
    let mut buf = Vec::new(); // New heap allocation each time
    let event = reader.read_event_into(&mut buf);
}
```

## Common Pitfalls

### Don't Skip Elements Without Checking Depth

```rust
// ✅ CORRECT
skip_element(reader, buf, limits, depth)?;

// ❌ WRONG - Depth not checked, could overflow stack
loop {
    match reader.read_event_into(buf) {
        Event::End(_) => break,
        _ => {}
    }
}
```

### Don't Use Panic-Happy Methods

Never `unwrap()` an attribute lookup. Decode attribute values with `parser/common.rs::attribute_value`, which never fails.

### Don't Ignore Limits

```rust
// ❌ WRONG - Unbounded growth
feed.entries.push(entry);

// ✅ CORRECT - Bounded with error handling
if feed.entries.is_at_limit(limits.max_entries) {
    feed.bozo = true;
    feed.bozo_exception = Some(format!("Entry limit exceeded: {}", limits.max_entries));
    skip_element(reader, buf, limits, depth)?;
} else {
    feed.entries.push(entry);
}
```

## References

- RSS 2.0 Spec: https://www.rssboard.org/rss-specification
- RSS 1.0 Spec: https://web.resource.org/rss/1.0/spec
- Atom 1.0 (RFC 4287): https://www.rfc-editor.org/rfc/rfc4287
- JSON Feed: https://www.jsonfeed.org/version/1.1/
- quick-xml docs: https://docs.rs/quick-xml/latest/quick_xml/
