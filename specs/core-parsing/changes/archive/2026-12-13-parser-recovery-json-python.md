---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[core-parsing/spec]]"
---

# Delta: parser-recovery-json-python (core-parsing)

> [!info]
> Merged into the spec. Change set: #668, #669, #670, #671, #673, #680, #682, #609, #562, #621, #660.

## ADDED

### FR-026

### FR-026

WHEN an XML parser reads an attribute value THE SYSTEM SHALL decode the predefined entities and numeric
references, including Atom `link`, `category`, `generator` `uri` and `version`, `content` `src` and
enclosure and media attributes (#680, #682), so URL checks see the decoded value.

WHEN an attribute value holds a bare `&` or an unknown entity THE SYSTEM SHALL keep that text
literally, decode the rest, keep the element and set `bozo` ("Bare ampersand in attribute value" or
"Unresolvable entity in text"), also for elements it skips (#673).

**Priority**: must

## MODIFIED

### FR-004

Old:

~~~text
WHEN XML is malformed or truncated THE SYSTEM SHALL keep the data read so far and set `bozo`.
~~~

New:

~~~text
WHEN XML is malformed or truncated THE SYSTEM SHALL keep the data read so far and set `bozo`.

WHEN reading ends on an XML error that cannot be recovered THE SYSTEM SHALL treat every later read as
end of file, keep the partly read item or entry with what was read (#671), and report
"XML parsing error: ...", which the truncation reason does not replace.
~~~

### FR-006

Old:

~~~text
SHALL set `bozo`; text that is read keeps the reference literally. An earlier, more specific
`bozo_exception` is kept; otherwise it is "Unresolvable entity in text" or a message naming the
affected scope. Only the five XML predefined entities and numeric references are resolved;
DTD-declared entities are never expanded. Attribute values are outside this requirement.
~~~

New:

~~~text
SHALL set `bozo`; text that is read keeps the reference literally. The entity reason is
"Unresolvable entity in text" everywhere (#609). Only the five XML predefined entities and numeric
references are resolved; DTD-declared entities are never expanded. Attribute values: FR-026.

WHEN several reasons apply in an XML feed THE SYSTEM SHALL keep a reason set by a parser for a
specific field or element (for example "Malformed XML attributes" or a GML dimension mismatch) over
every reason the reader records. The reader reasons rank, highest first: XML parsing error,
mismatched end tag, text truncation, unresolved entity, missing xhtml `div` wrapper, excess nesting
depth, bare `&` in text, bare `&` in an attribute value.
~~~

### FR-010

Old:

~~~text
honouring `type` on text constructs (text, html, xhtml), `xml:lang` and `xml:base`.
~~~

New:

~~~text
honouring `type` on text constructs (text, html, xhtml), `xml:lang` and `xml:base`. Source title and
rights follow their declared `type`.
~~~

### FR-021

Old:

~~~text
### FR-021

WHEN an element read as text by an XML parser contains child elements THE SYSTEM SHALL consume the
whole element, so no child is taken for a field of the enclosing feed or entry, and SHALL build the
value by field kind:

- Prose fields keep the text of the element and of every descendant, in document order; child markup
  is dropped. Prose fields are titles, subtitles, descriptions, summaries, rights and copyright,
  Atom `content` and other non-xhtml text constructs, `content:encoded`, iTunes title, subtitle and
  summary, Media RSS title and description, Dublin Core `title`, `description` and `rights`, image
  and textInput title and description, and source title and rights.
- Every other field (ids, URLs, dates, person names and the like) keeps the value up to the first
  child end tag, so `<author><name>A</name><uri>u</uri></author>` is `A`.

Text inside child elements nested beyond `max_nesting_depth` is dropped and sets `bozo` ("XML
nesting depth exceeds maximum inside a text element"); direct text, the element, its siblings and
later items are kept. The event loop that opens a child element is the only place that decrements
the nesting depth again, so an over-limit item leaves the depth unchanged for its siblings (#608). The double decrement
was observable only in RSS 2.0; Atom and RSS 1.0 were already correct and now share the same rule. W3C Geo wrappers are not consumed ([[namespaces/spec]] FR-006).
~~~

New:

~~~text
### FR-021

WHEN an element read as text by an XML parser contains child elements THE SYSTEM SHALL consume the
whole element, so no child is taken for a field of the enclosing feed or entry, and SHALL build the
value by field kind:

- Sanitized prose fields (the fields of [[safety/spec]] FR-001: titles, subtitles, descriptions,
  summaries, rights, content, `content:encoded`, iTunes and Media RSS text, Dublin Core `title`,
  `description` and `rights`, image, textInput and source text) keep the child markup (#621). The value
  is the inner XML of the element and, where the field has a type, is typed `xhtml` (content: `application/xhtml+xml`) whatever type the
  feed declared.
- Other prose fields (podcast funding message, soundbite title) keep the text of the element and of
  every descendant, in document order, and drop the markup.
- Every other field (ids, URLs, dates, person names and the like) keeps the value up to the first child
  end tag, so `<author><name>A</name><uri>u</uri></author>` is `A`.

In a markup value, references in the text before the first child stay as written, and CDATA stays
markup, except in an Atom `type="text"` construct or `text/plain` content, where it is literal text.
A value without child elements is the decoded text. The value never exceeds `max_text_length` bytes
before sanitization and a cut leaves no partial tag or reference; a cut sets `bozo`.

Content inside child elements nested beyond `max_nesting_depth` is dropped and sets `bozo` ("XML nesting
depth exceeds maximum"); direct text, the element, its siblings and later items are kept. The event loop
that opens a child element is the only place that decrements the nesting depth again, so an over-limit
item leaves the depth unchanged for its siblings (#608). W3C Geo wrappers are not consumed
([[namespaces/spec]] FR-006).
~~~

### FR-023

Old:

~~~text
WHEN the XML reader returns a `SyntaxError` THE SYSTEM SHALL recreate the reader from the next `<`
and continue, at most once per `SyntaxError` kind; a second error of the same kind (for example a
second broken CDATA) loses the tail of the document (#663). WHEN the first pass resynchronised THE
SYSTEM SHALL run a second pass that implies end tags before the format's exact item or entry name
(`item` for RSS 2.0, the local name for RSS 1.0, `entry` for Atom) and SHALL take its result only
when it has strictly more entries. An item nested below another item (a foreign or xhtml subtree
inside it) does not trigger an implied close; an item directly inside an unclosed item does.
WHEN a `<textInput>` is nested inside a `<textInput>` THE SYSTEM SHALL count the nesting so the
inner end tag does not end the outer element.
~~~

New:

~~~text
WHEN the XML reader returns a `SyntaxError` THE SYSTEM SHALL recreate the reader from the next `<`
and continue, at most once per `SyntaxError` kind; a second error of the same kind (for example a
second broken CDATA) ends reading (FR-004) (#663).

WHEN the first pass resynchronised THE SYSTEM SHALL run a second pass that implies end tags before the
format's item or entry start tag (`item` for RSS 2.0 and RSS 1.0, `entry` for Atom) and SHALL take its
result only when it has strictly more entries (#668, #669, #670). The first pass records which
elements it closed because they were left open (at most 4096). In the second pass:

- An item that is open innermost, with no other item open above the container, is closed as the
  direct predecessor of the new item.
- An open item with elements above it is closed only when the first pass recorded the item and every
  element above it as left open; so an item inside a properly closed foreign or xhtml subtree closes
  nothing.
- The RSS 1.0 `channel` is closed implicitly only when the first pass recorded it as left open, so the
  items of an unclosed `channel` are extracted.

An RSS 1.0 item is `item`, unprefixed or with a prefix that the root does not bind to a namespace
other than RSS 1.0 or RSS 0.90 (`http`/`https`, trailing slash and case ignored).

WHEN a `<textInput>` is nested inside a `<textInput>` THE SYSTEM SHALL count the nesting so the
inner end tag does not end the outer element.
~~~

### FR-025

Old:

~~~text
returns the `quick_xml` error) and `FeedError::xml` is its only constructor.
~~~

New:

~~~text
returns the `quick_xml` error). The parser never returns this variant (XML errors are reported through
`bozo`); `FeedError::xml` exists only for tests.
~~~

### Edge cases: nesting

Old:

~~~text
| Nesting beyond `max_nesting_depth` | The affected element is abandoned and `bozo` set |
~~~

New:

~~~text
| Nesting beyond `max_nesting_depth` | Inline markup and categories are dropped ("XML nesting depth exceeds maximum"); a skipped unknown element abandons its item ("... exceeds maximum of N"); `bozo` |
~~~

### Edge cases: prose child

Old:

~~~text
| Text after a child element inside a prose field | Kept (FR-021) |
~~~

New:

~~~text
| Child elements inside a prose field | Markup kept and typed `xhtml` in sanitized fields, text only elsewhere (FR-021) |
~~~

### Edge cases: second SyntaxError

Old:

~~~text
| Second `SyntaxError` of the same kind | Tail of the document lost, `bozo` (FR-023) |
~~~

New:

~~~text
| Second `SyntaxError` of the same kind | Reading ends, the partial item is kept, `bozo` (FR-004, FR-023) |
| Document truncated inside the last item | The partial item is kept, `bozo` (FR-004) |
| Elements left open inside an item | Later items are extracted, `bozo` (FR-023) |
| Bare `&` in an attribute value | Element kept, `bozo` (FR-026) |
~~~

### SC-003

Old:

~~~text
`test_662_bare_ampersand.rs`, `test_663_resync_recovery.rs` | pass |
~~~

New:

~~~text
`test_662_bare_ampersand.rs`, `test_663_resync_recovery.rs`, `test_609_entity_reason.rs`, `test_621_prose_markup.rs`, `test_668_unclosed_in_item.rs`, `test_669_broken_markup_split.rs`, `test_670_rss10_item_names.rs`, `test_671_partial_item.rs`, `test_673_bare_ampersand_attribute.rs`, `test_680_atom_attribute_unescape.rs`, `test_682_atom_attributes.rs`, `test_recovery_edges.rs`, `test_recovery_review.rs` | pass |
~~~

### Known discrepancies

Old:

~~~text
- Child markup is dropped from prose fields, so the text of adjacent block elements is glued
  together (#621).
- Per-parser entity `bozo` plumbing duplicates the reader-level record (#609).
- `parse_json_feed` (crate-internal path) returns `Err` for a missing `version`; unreachable
  through `parse`, which classifies such input as unknown.
- The element form is passed to parser helpers as `is_empty: bool` (#562).
~~~

New:

~~~text
- Items of a feed that is both damaged and truncated are not recovered (#685).
- Recovery stops at about half of `max_nesting_depth` items when every item leaves an element open (#686).
- A foreign `item` whose prefix is declared on the element itself is still taken for an item (#687).
~~~

## REMOVED

(none)

## Deviations

- Only the second pass receives the item scope; the first pass needs no item names.
- The truncation reason text is unchanged (team-lead).
- Skipped unknown elements over the depth limit keep the older reason text; unifying it would change how `skip_element` aborts an item.
