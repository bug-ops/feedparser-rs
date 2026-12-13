"""#715: compare `feedparser_rs` with Python feedparser over a committed corpus.

The corpus is the XML workspace fixtures plus the documents in `tests/corpus`; JSON Feed is left
out because `feedparser` does not parse it. A field that differs and is not listed in `INTENDED`
fails, and so does a listed field that no longer differs.
"""

import html
import pathlib
import re
from html.parser import HTMLParser

import feedparser
import feedparser_rs
import pytest

TESTS = pathlib.Path(__file__).parent
FIXTURES = TESTS.parents[2] / "tests" / "fixtures"
CORPUS = TESTS / "corpus"
DOCUMENTS = {
    path.relative_to(root).as_posix(): path
    for root in (FIXTURES, CORPUS)
    for path in sorted(root.rglob("*"))
    if path.suffix == ".xml"
}


class TextContent(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.parts = []

    def handle_data(self, data):
        self.parts.append(data)


def collapse(value):
    return re.sub(r"\s+", " ", value).strip() if value else None


def summary_text(node):
    value = node.get("summary")
    if not value:
        return None
    detail = node.get("summary_detail")
    kind = detail.get("type") if isinstance(detail, dict) else getattr(detail, "type", None)
    if kind == "text/plain":
        return collapse(value)
    parser = TextContent()
    parser.feed(value)
    parser.close()
    return collapse(html.unescape("".join(parser.parts)))


def field(item, name):
    return item.get(name) if isinstance(item, dict) else getattr(item, name, None)


def records(items, *names):
    rows = [tuple(field(item, name) or None for name in names) for item in items or []]
    return [row for row in rows if any(row)]


def stored(node, key):
    """Read `key` without the deprecated fallbacks of `feedparser`'s dictionaries."""
    if isinstance(node, feedparser.FeedParserDict):
        return dict.get(node, key)
    return node.get(key)


def date(node, key):
    value = stored(node, key)
    return tuple(value)[:6] if value else None


def view(node):
    """The compared fields of a feed or an entry."""
    return {
        "title": collapse(node.get("title")),
        "link": node.get("link") or None,
        "id": node.get("id") or None,
        "summary": summary_text(node),
        "published": date(node, "published_parsed"),
        "updated": date(node, "updated_parsed"),
        "authors": records(node.get("authors"), "name", "email"),
        "tags": records(node.get("tags"), "term", "scheme"),
        "links": records(node.get("links"), "rel", "href"),
        "enclosures": [
            (row[0], row[1], None if row[2] is None else str(row[2]))
            for row in records(node.get("enclosures"), "href", "type", "length")
        ],
    }


def differences(data):
    """`{field path: (feedparser value, feedparser_rs value)}` for every differing field."""
    ours = feedparser_rs.parse(data)
    theirs = feedparser.parse(data)
    found = {}
    if len(ours.entries) != len(theirs.entries):
        found["entries"] = (len(theirs.entries), len(ours.entries))
    pairs = [("feed", theirs.feed, ours.feed)]
    pairs += [
        (f"entries[{i}]", a, b)
        for i, (a, b) in enumerate(zip(theirs.entries, ours.entries, strict=False))
    ]
    for prefix, a, b in pairs:
        expected, actual = view(a), view(b)
        for name, value in expected.items():
            if value != actual[name]:
                found[f"{prefix}.{name}"] = (value, actual[name])
    return found


UPDATED = "`updated` falls back to the publication date (#275)"
ID_LINK = "`feedparser` copies the entry or feed id into an absent `link`"
ENTITY = "DTD entities are never expanded; the reference stays as text in an HTML-typed value"
INHERITED = "an Atom entry without an author inherits the feed author (RFC 4287)"
NAME_EMAIL = "`authors` splits `email (name)` as `author_detail` does"
RDF_ID = "the channel `rdf:about` is exposed as `feed.id`"
MEDIA_KEYWORDS = "known gap: `media:keywords` are not added to `tags`"


def listed(reason, *paths):
    return dict.fromkeys(paths, reason)


def entries(field_name, count):
    return [f"entries[{i}].{field_name}" for i in range(count)]


# document -> {field path: why feedparser_rs differs}
INTENDED: dict[str, dict[str, str]] = {
    "683_url_schemes.xml": listed("script URLs are removed", "entries[0].link", "entries[0].links"),
    "696_atom_in_rss.xml": listed(ID_LINK, "feed.link"),
    "698_rss_authors.xml": listed(NAME_EMAIL, *entries("authors", 2)),
    "699_offset_colon.xml": listed(UPDATED, *entries("updated", 2)),
    "atom/atom03.xml": listed(INHERITED, "entries[1].authors"),
    "atom/id-only-no-link.xml": listed(UPDATED, "entries[0].updated"),
    "atom/media-rating-keywords.xml": listed(MEDIA_KEYWORDS, "feed.tags"),
    "atom/with-content.xml": listed(INHERITED, "entries[1].authors"),
    "atom/with-enclosures.xml": listed(ID_LINK, *[f"entries[{i}].link" for i in (1, 2, 3)]),
    "atom/xml-lang.xml": listed(ID_LINK, "feed.link"),
    "malformed/doctype-entity-declaration.xml": listed(ENTITY, "feed.title", "entries[0].title"),
    "malformed/entry-entity-atom10.xml": listed(ID_LINK, "feed.link", "entries[0].link"),
    "malformed/entry-entity-rss10.xml": {
        "feed.id": RDF_ID,
        "entries[0].title": ENTITY,
    },
    "malformed/entry-entity-rss20.xml": listed(ENTITY, "entries[0].title", "entries[0].summary"),
    "malformed/invalid-dates.xml": {
        "entries[1].published": "an impossible date is rejected instead of rolled over",
        "entries[3].updated": UPDATED,
    },
    "malformed/malformed-namespace-uri.xml": listed(
        "a prefix bound to a foreign URI is not read as iTunes", "feed.authors"
    ),
    "malformed/missing-closing-tag.xml": {
        "entries[0].updated": UPDATED,
        "entries[1].summary": "the unclosed description is recovered",
    },
    "malformed/xml-bomb-billion-laughs.xml": listed(ENTITY, "feed.title"),
    "media/atom_feed_media.xml": listed(MEDIA_KEYWORDS, "feed.tags"),
    "media/rss_channel_media.xml": listed(MEDIA_KEYWORDS, "feed.tags"),
    "podcast/itunes-basic.xml": listed(UPDATED, *entries("updated", 2)),
    "rss/basic.xml": listed(UPDATED, "feed.updated", *entries("updated", 2)),
    "rss/media-rating-keywords.xml": listed(MEDIA_KEYWORDS, "feed.tags"),
    "rss/timezone-minus0500.xml": listed(UPDATED, "feed.updated", "entries[0].updated"),
    "rss/timezone-plus0200.xml": listed(UPDATED, "feed.updated", "entries[0].updated"),
    "rss/with-categories.xml": listed(UPDATED, *entries("updated", 2)),
    "rss/with-enclosures.xml": listed(UPDATED, *entries("updated", 2)),
    "rss10_dc_date.xml": {
        "feed.id": RDF_ID,
        "entries[0].published": "`dc:date` also fills `published`",
    },
    "threading/malformed_threading.xml": listed(ID_LINK, "feed.link", *entries("link", 8)),
}


@pytest.mark.parametrize("name", DOCUMENTS)
def test_matches_feedparser(name):
    found = differences(DOCUMENTS[name].read_bytes())
    intended = INTENDED.get(name, {})
    undeclared = {path: pair for path, pair in found.items() if path not in intended}
    assert not undeclared, "differs from feedparser: (feedparser, feedparser_rs)"
    assert set(intended) <= set(found), "listed differences that are gone"


def test_every_listed_document_exists():
    assert set(INTENDED) <= set(DOCUMENTS)
