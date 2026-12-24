---
applyTo: "crates/feedparser-rs-py/**"
---

# Python Bindings Instructions

## Mission-Critical: API Compatibility

These bindings MUST be a drop-in replacement for Python's `feedparser` library. Every function, class, attribute, and return type must match exactly.

**Target API:**
```python
import feedparser

# Parse from various sources
d = feedparser.parse('https://example.com/feed.xml')
d = feedparser.parse(open('feed.xml').read())
d = feedparser.parse(b'<rss>...</rss>')

# Access fields (these names are MANDATORY)
d.version           # 'rss20', 'atom10', etc.
d.bozo              # True/False
d.bozo_exception    # String or None
d.encoding          # 'utf-8', etc.
d.feed.title        # Feed title
d.feed.link         # Feed link
d.entries[0].title  # Entry title
d.entries[0].published_parsed  # time.struct_time (NOT DateTime!)
```

## PyO3 Fundamentals

### Module Setup

**Located in:** `src/lib.rs`

```rust
use pyo3::prelude::*;

#[pymodule(gil_used = false)]
fn _feedparser_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(parse, m)?)?;
    m.add_function(wrap_pyfunction!(parse_url, m)?)?;
    m.add_class::<PyParsedFeed>()?;
    m.add_class::<PyFeedMeta>()?;
    m.add_class::<PyEntry>()?;
    // ... other classes
    Ok(())
}
```

**The public module is `feedparser_rs`**; the native module is `_feedparser_rs`, re-exported by `python/feedparser_rs`. It declares `gil_used = false`, so keep it safe for free-threaded interpreters.

### Main Parse Functions

`parse`, `parse_with_limits`, `parse_url` and `parse_url_with_limits` live in `src/lib.rs`. `parse` has this signature:

```rust
#[pyo3(signature = (source, /, etag=None, modified=None, user_agent=None, sanitize_html=true, resolve_relative_uris=true))]
```

**Rules:**
1. `source` is a `str` (URL or XML), `bytes`, another buffer, or an object with a `read` method
2. Return `PyResult<PyParsedFeed>` (never panic)
3. Raise `ValueError` for content errors and `FetchError` subclasses for fetch failures
4. Check `max_feed_size_bytes` before a conversion that copies the source
5. Release the GIL with `py.detach` while parsing and fetching

## Python Class Mapping

Wrapper classes live in `src/types/`: `parsed_feed.rs` (`FeedParserDict`), `feed_meta.rs`, `entry.rs` and `common.rs`. The Python name of the result class MUST be `"FeedParserDict"` (matches Python feedparser).

**Rules:**
1. Expose fields with `#[getter]` and keep attribute and dict access in step (`dict.rs`, `keys.rs`)
2. Clone only when necessary (prefer references)
3. `items` is the mapping method, not an alias of `entries`

## Date Conversion (CRITICAL)

### time.struct_time Requirement

Python feedparser returns `time.struct_time` for `*_parsed` fields. This is MANDATORY for compatibility.

Use the helpers in `src/types/datetime.rs`: `optional_datetime_to_struct_time` for `*_parsed` getters and `timestamp_to_rfc3339` for normalized strings.

**CRITICAL**:
- `published`, `updated` and `created` → the raw string from the feed
- `published_parsed` and the other `*_parsed` fields → `time.struct_time` in UTC

### time.struct_time Format

```python
# Python time.struct_time fields
(
    tm_year,    # e.g., 2024
    tm_mon,     # 1-12
    tm_mday,    # 1-31
    tm_hour,    # 0-23
    tm_min,     # 0-59
    tm_sec,     # 0-59
    tm_wday,    # 0-6 (Monday=0)
    tm_yday,    # 1-366 (day of year)
    tm_isdst,   # 0, 1, or -1
)
```

**jiff mapping** (`dt` is `Offset::UTC.to_datetime(timestamp)`):
- `dt.year()` → `tm_year`
- `dt.month()` → `tm_mon`
- `dt.day()` → `tm_mday`
- `dt.hour()` → `tm_hour`
- `dt.minute()` → `tm_min`
- `dt.second()` → `tm_sec`
- `dt.weekday().to_monday_zero_offset()` → `tm_wday` (Monday=0)
- `dt.day_of_year()` → `tm_yday` (day of year)
- `0` → `tm_isdst` (timestamps are UTC)

## Error Handling

### Exception Mapping

- `TypeError` for an unsupported `source` type
- `ValueError` for content errors and input over the size limit
- `FetchError` subclasses (`src/fetch_error.rs`) for fetch failures
- `NotImplementedError` for a build without the `http` feature

Map core errors with `convert_feed_error` (`src/error.rs`). NEVER panic (always return `PyResult`).

## Object Ownership

Wrapper classes own the converted core data and cache nested Python objects (`src/types/cached.rs`), so that a property returns the same object each time and edits persist. A new nested object also needs pickle support (`src/pickle.rs`).

Do not use lifetime parameters on `#[pyclass]` types.

## Testing Python Bindings

### pytest Setup

**Located in:** `tests/test_basic.py`

```python
import pytest
import feedparser_rs

def test_parse_rss20():
    xml = b"""<?xml version="1.0"?>
    <rss version="2.0">
        <channel>
            <title>Test Feed</title>
            <link>http://example.com</link>
        </channel>
    </rss>"""

    feed = feedparser_rs.parse(xml)

    assert feed.version == "rss20"
    assert not feed.bozo
    assert feed.feed.title == "Test Feed"
    assert feed.feed.link == "http://example.com"

def test_bozo_flag_on_malformed():
    xml = b"<rss><channel><title>Broken</channel></rss>"  # Missing </title>

    feed = feedparser_rs.parse(xml)

    assert feed.bozo is True
    assert feed.bozo_exception is not None
    assert feed.feed.title == "Broken"  # Still parsed!

def test_published_parsed_returns_struct_time():
    xml = b"""<rss version="2.0"><channel><item>
        <pubDate>Mon, 01 Jan 2024 12:00:00 GMT</pubDate>
    </item></channel></rss>"""

    feed = feedparser_rs.parse(xml)
    entry = feed.entries[0]

    assert entry.published_parsed is not None
    assert entry.published_parsed.tm_year == 2024
    assert entry.published_parsed.tm_mon == 1
    assert entry.published_parsed.tm_mday == 1
```

### Compatibility Tests

Test against actual Python feedparser:

```python
import feedparser  # Original library
import feedparser_rs

def test_compatibility_with_feedparser():
    xml = open("tests/fixtures/rss/example.xml").read()

    # Parse with both libraries
    fp_result = feedparser.parse(xml)
    fprs_result = feedparser_rs.parse(xml)

    # Compare results
    assert fprs_result.version == fp_result.version
    assert fprs_result.feed.title == fp_result.feed.title
    assert len(fprs_result.entries) == len(fp_result.entries)
```

## Performance Optimization

### Release the GIL for CPU-Intensive Work

```rust
let parsed = py
    .detach(|| core::parse_with_options(bytes, options))
    .map_err(convert_feed_error)?;
PyParsedFeed::from_core(py, parsed)
```

**Why?** Parsing is CPU-bound. Releasing the GIL allows other Python threads to run.

## maturin Configuration

**Located in:** `crates/feedparser-rs-py/pyproject.toml`

```toml
[tool.maturin]
python-source = "python"
module-name = "feedparser_rs._feedparser_rs"
```

## Development Workflow

```bash
mise run build:python   # build a wheel and install it into the project venv
mise run test:python    # build and run pytest
mise run lint:python    # ruff
```

The crate enables the pyo3 `abi3-py311` feature, so each platform builds one `cp311-abi3` wheel that installs on CPython 3.11 and later. Do not use CPython APIs outside the stable ABI.

## Common Pitfalls

### Don't Return Rust Types Directly

```rust
// ❌ WRONG - Can't return Rust type to Python
#[pyfunction]
fn parse(data: &[u8]) -> ParsedFeed {
    feedparser_rs_core::parse(data).unwrap()
}

// ✅ CORRECT - Wrap in PyO3 class
#[pyfunction]
fn parse(py: Python<'_>, data: &[u8]) -> PyResult<PyParsedFeed> {
    let parsed = core::parse(data).map_err(convert_feed_error)?;
    PyParsedFeed::from_core(py, parsed)
}
```

### Don't Use .unwrap() or .expect()

```rust
// ❌ WRONG - Panics crash Python
let dt = parse_date(&text).unwrap();

// ✅ CORRECT - Return PyResult
let dt = parse_date(&text)
    .ok_or_else(|| PyValueError::new_err("Invalid date"))?;
```

### Don't Forget #[getter] Attribute

```rust
// ❌ WRONG - Not accessible from Python
#[pymethods]
impl PyEntry {
    fn title(&self) -> Option<&str> {  // Missing #[getter]
        self.inner.title.as_deref()
    }
}

// ✅ CORRECT
#[pymethods]
impl PyEntry {
    #[getter]
    fn title(&self) -> Option<&str> {
        self.inner.title.as_deref()
    }
}
```

### Don't Break Python's __repr__

```rust
// ✅ GOOD - Provide helpful __repr__
#[pymethods]
impl PyEntry {
    fn __repr__(&self) -> String {
        format!(
            "Entry(title={:?}, link={:?})",
            self.inner.title,
            self.inner.link
        )
    }
}
```

## References

- PyO3 documentation: https://pyo3.rs/
- Python feedparser API: https://feedparser.readthedocs.io/
- maturin guide: https://www.maturin.rs/
- time.struct_time: https://docs.python.org/3/library/time.html#time.struct_time
