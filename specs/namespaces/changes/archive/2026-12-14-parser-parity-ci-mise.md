---
tags:
  - sdd
  - delta
  - namespaces
created: 2026-12-14
status: permanent
related:
  - "[[namespaces/spec]]"
---

# Delta: XML namespaces (parser-parity-ci-mise)

Issues: #723, #724, #726.

## ADDED

### FR-012

WHEN an RSS 2.0 channel, RSS 1.0 channel or Atom feed has a child that is not a core element of its
format THE SYSTEM SHALL classify it and read it through one shared dispatch
(`parser/feed_ns.rs`), so the three formats give equal feed fields for equal elements (#723):

- Dublin Core, Media RSS, iTunes, Podcast 2.0, GeoRSS, W3C Geo, Syndication and Creative Commons are
  read in all three. RSS 1.0 channels gain iTunes (with the same feed-level promotions as RSS 2.0
  and Atom), Atom and `cc:license`; Atom feeds gain Syndication and `cc:license`.
- From the Atom vocabulary, an RSS channel reads `atom:link` (`rel="next"` sets `next_url`),
  `atom:id` and `atom:author`; other Atom elements there are skipped.
- An unprefixed element that is not core is read as a bare iTunes element, then as bare `license`,
  in all three formats. Python feedparser does neither for Atom or RSS 1.0 feeds (deviation).
- Content, Slash, WFW, Threading and unknown elements are skipped.

**Priority**: must

### FR-013

WHEN a child of `media:group`, `media:content` or `itunes:category` carries a prefix THE SYSTEM
SHALL resolve it by the declarations in scope, inline ones included (#724). A prefix that the root
binds to a known vocabulary and an inner element rebinds to an unknown namespace is foreign there
and SHALL NOT fall back to its conventional meaning.

**Priority**: should

### FR-014

WHEN a channel or feed holds `media:keywords` THE SYSTEM SHALL add each non-empty comma-separated
term to `feed.tags`, within `max_tags` and reported once per term, scheme and label (#726).

**Priority**: should

### FR-015

WHEN a `cc:license` or `creativeCommons:license` element gives a URL with an acceptable scheme
([[safety/spec]] FR-009) THE SYSTEM SHALL set `license` from it, at feed and at entry level,
independently of the `rel="license"` link, which a full link collection drops. An unacceptable URL
neither sets nor overwrites `license` (#723).

**Priority**: must

## MODIFIED

### FR-002

Old:

> | Syndication `sy:`/`syn:` | updatePeriod, updateFrequency, updateBase | `FeedMeta::syndication` | yes | no | yes |

New:

> | Syndication `sy:`/`syn:` | updatePeriod, updateFrequency, updateBase | `FeedMeta::syndication` | yes | yes | yes |

### FR-002

Old:

> | Media RSS `media:` | content, group, thumbnail, title, description, keywords, category, rating, credit, copyright | `media_*`, tags, enclosures | yes | yes | yes |

New:

> | Media RSS `media:` | content, group, thumbnail, title, description, keywords, category, rating, credit, copyright | `media_*`, tags (FR-014), enclosures | yes | yes | yes |

### FR-002

Old:

> | Atom in RSS | `atom:link`, `id`, `title`, `summary`, `content`, `category`, `author`, `contributor`, `updated`, `published` and the other core text elements | as for Atom entries ([[core-parsing/spec]] FR-029) | yes | native | yes |

New:

> | Atom in RSS items (channel level: FR-012) | `atom:link`, `id`, `title`, `summary`, `content`, `category`, `author`, `contributor`, `updated`, `published` and the other core text elements | as for Atom entries ([[core-parsing/spec]] FR-029) | yes | native | yes |

### FR-003

Old:

> where a declaration on the element or an ancestor counts, and by its conventional prefix when no
> known URI is bound (FR-009). Feed-level dispatch is per format.

New:

> where a declaration on the element or an ancestor counts, and by its conventional prefix when no
> known URI is bound (FR-009). Channel and feed children are classified the same way (FR-012), and so
> are the children of `media:*` and `itunes:category` (FR-013).

### FR-009

Old:

> - An element bound to an unknown namespace is skipped. In RSS 1.0

New:

> - An element bound to an unknown namespace is skipped, unless its prefix is a conventional one of
>   FR-002, which is then honoured. In RSS 1.0

### Edge cases

Old:

> | Invalid coordinates | No location is produced |

New:

> | Invalid coordinates | No location is produced |
> | Conventional prefix rebound to an unknown namespace inside `media:*` or `itunes:category` | Element foreign, not read (FR-013) |

## REMOVED

### Open item #724

> - Prefixes declared inline on children of `media:group` and `media:content` are missed (#724).

### Open item #726

> - `media:keywords` are not exposed as tags (#726).

## Deviations

- The `cc:license` rule of FR-015 was also applied to the entry-level handler, which had the same defect (approved by the architect).
