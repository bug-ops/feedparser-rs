---
tags:
  - sdd
  - delta
  - safety
created: 2026-12-14
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: Sanitization (parser-parity-ci-mise)

Issues: #716.

## ADDED

### FR-017

WHEN a value without a declared type has no markup signal ([[text-processing/spec]] FR-012) THE
SYSTEM SHALL leave it unsanitized. Such a value is not HTML-inert and consumers must escape it.
As defence in depth, inserted unescaped into element content and followed by markup of the
consumer, it cannot:

1. give an element an attribute value taken from itself;
2. create an active element or a closed custom element (but see the `@` exemption below);
3. leave an absorbing element open, where it would take the attributes of the consumer's next tag;
4. emit an end tag, comment, doctype or bogus comment that reaches past the value.

It can create other elements and leave them open (a closed `<form>` or `<table>` without attributes
is plain; an unclosed `a`, `img` or custom element takes the attribute names of the next consumer
tag), hide its own text in a closed bogus comment and change layout. Not covered: insertion into
attribute values, RCDATA or script context, next to another unescaped feed value, inside `<svg>` or
`<math>`, tree-builder effects and page-defined custom elements. A closed tag whose name holds both
`-` and `@` is not counted as a custom element (it is not a valid custom element name).

A property test in `test_716_plain_text_with_angle_brackets.rs` checks clauses 1 to 4 on the
`html5ever` tokenizer.

**Priority**: must

## MODIFIED

(none)

## REMOVED

(none)
