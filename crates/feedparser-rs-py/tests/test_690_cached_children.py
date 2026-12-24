"""#690: a feed or entry hands out the same child objects on every access, so edits persist."""

import copy
import pickle
from collections.abc import Callable
from typing import Any

import feedparser_rs
import pytest
from test_725_nested_pickle import ROUND_TRIPS

ATOM = b"""<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title><subtitle>s</subtitle>
<summary>m</summary><rights>r</rights><generator uri="http://a/g">g</generator><link href="http://a/"/>
<author><name>a</name></author><contributor><name>c</name></contributor>
<entry><title>e</title><summary>s</summary><rights>r</rights><link href="http://a/1"/>
<link rel="enclosure" href="http://a/e" type="a/b" length="1"/>
<source><link href="http://a/s"/></source>
<author><name>a</name></author><contributor><name>c</name></contributor></entry></feed>"""

RSS = b"""<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>t</title><managingEditor>a@b.c (A)</managingEditor><webMaster>w@b.c (W)</webMaster>
<image><url>http://a/i</url></image>
<item><title>e</title><itunes:image href="http://a/it"/></item></channel></rss>"""

# Any: the extension module ships no type stubs.
Owner = Callable[[feedparser_rs.FeedParserDict], Any]

OWNERS: dict[str, Owner] = {"feed": lambda d: d.feed, "entry": lambda d: d.entries[0]}

LISTS = [
    ("feed", "links"),
    ("feed", "authors"),
    ("feed", "contributors"),
    ("entry", "links"),
    ("entry", "authors"),
    ("entry", "contributors"),
    ("entry", "enclosures"),
]

DETAILS = [
    (ATOM, "feed", "title_detail"),
    (ATOM, "feed", "subtitle_detail"),
    (ATOM, "feed", "summary_detail"),
    (ATOM, "feed", "rights_detail"),
    (ATOM, "feed", "generator_detail"),
    (ATOM, "feed", "author_detail"),
    (RSS, "feed", "publisher_detail"),
    (ATOM, "entry", "title_detail"),
    (ATOM, "entry", "summary_detail"),
    (ATOM, "entry", "rights_detail"),
    (ATOM, "entry", "author_detail"),
]

# Every child that carries a `json_extensions` dict, the only state Python code can change.
MUTABLE: list[tuple[bytes, str, Callable[[Any], Any]]] = [
    (ATOM, "feed", lambda o: o.links[0]),
    (ATOM, "feed", lambda o: o.authors[0]),
    (ATOM, "feed", lambda o: o.contributors[0]),
    (ATOM, "feed", lambda o: o.author_detail),
    (RSS, "feed", lambda o: o.publisher_detail),
    (ATOM, "entry", lambda o: o.links[0]),
    (ATOM, "entry", lambda o: o.authors[0]),
    (ATOM, "entry", lambda o: o.contributors[0]),
    (ATOM, "entry", lambda o: o.author_detail),
    (ATOM, "entry", lambda o: o.enclosures[0]),
    (ATOM, "entry", lambda o: o.source.links[0]),
    (RSS, "feed", lambda o: o.image.links[0]),
    (RSS, "entry", lambda o: o.image.links[0]),
]
MUTABLE_IDS = [
    "feed-link",
    "feed-author",
    "feed-contributor",
    "feed-author_detail",
    "feed-publisher_detail",
    "entry-link",
    "entry-author",
    "entry-contributor",
    "entry-author_detail",
    "entry-enclosure",
    "entry-source-link",
    "feed-image-link",
    "entry-image-link",
]


@pytest.mark.parametrize(("owner", "name"), LISTS)
def test_list_getter_returns_the_same_objects(owner: str, name: str) -> None:
    obj = OWNERS[owner](feedparser_rs.parse(ATOM))
    first = getattr(obj, name)
    assert first

    for again in (getattr(obj, name), obj[name], obj.get(name)):
        assert len(again) == len(first)
        assert all(a is b for a, b in zip(again, first, strict=True))
    assert getattr(obj, name) == first


@pytest.mark.parametrize(("data", "owner", "name"), DETAILS)
def test_detail_getter_returns_the_same_object(data: bytes, owner: str, name: str) -> None:
    obj = OWNERS[owner](feedparser_rs.parse(data))
    first = getattr(obj, name)
    assert first is not None

    assert getattr(obj, name) is first
    assert obj[name] is first
    assert obj.get(name) is first


def test_absent_children_stay_absent() -> None:
    entry = feedparser_rs.parse(RSS).entries[0]
    for _ in range(2):
        assert entry.author_detail is None
        assert entry.summary_detail is None
        assert entry.links == []
        assert entry.enclosures == []


def test_issue_reproducer() -> None:
    d = feedparser_rs.parse(
        b'{"version":"https://jsonfeed.org/version/1.1","title":"t",'
        b'"authors":[{"name":"a","_x":1}],"items":[]}'
    )
    d.feed.authors[0].json_extensions["y"] = 2
    assert d.feed.authors[0].json_extensions == {"_x": 1, "y": 2}


@pytest.mark.parametrize(("data", "owner", "child"), MUTABLE, ids=MUTABLE_IDS)
def test_edit_through_a_getter_persists(
    data: bytes, owner: str, child: Callable[[Any], Any]
) -> None:
    d = feedparser_rs.parse(data)
    child(OWNERS[owner](d)).json_extensions["kept"] = 1
    assert child(OWNERS[owner](d)).json_extensions == {"kept": 1}


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize(("data", "owner", "child"), MUTABLE, ids=MUTABLE_IDS)
def test_round_trip_keeps_edits(
    data: bytes,
    owner: str,
    child: Callable[[Any], Any],
    round_trip: Callable[[object], object],
) -> None:
    d = feedparser_rs.parse(data)
    child(OWNERS[owner](d)).json_extensions["kept"] = 1

    for clone in (round_trip(OWNERS[owner](d)), OWNERS[owner](round_trip(d))):
        assert child(clone).json_extensions == {"kept": 1}


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize("owner", OWNERS)
def test_round_trip_before_any_child_is_read(
    owner: str, round_trip: Callable[[object], object]
) -> None:
    clone = round_trip(OWNERS[owner](feedparser_rs.parse(ATOM)))
    original = OWNERS[owner](feedparser_rs.parse(ATOM))
    for name in ("links", "authors", "contributors"):
        assert [repr(x) for x in getattr(clone, name)] == [repr(x) for x in getattr(original, name)]
        assert getattr(clone, name)[0] is getattr(clone, name)[0]
    assert clone.author_detail is clone.author_detail


@pytest.mark.parametrize(("data", "owner", "child"), MUTABLE, ids=MUTABLE_IDS)
def test_deepcopy_shares_no_child_and_copy_shares_all(
    data: bytes, owner: str, child: Callable[[Any], Any]
) -> None:
    original = OWNERS[owner](feedparser_rs.parse(data))
    kept = child(original)

    deep = copy.deepcopy(original)
    child(deep).json_extensions["added"] = 1
    assert "added" not in kept.json_extensions

    assert child(copy.copy(original)) is kept


def test_pickle_keeps_a_child_and_its_parent_together() -> None:
    feed = feedparser_rs.parse(ATOM).feed
    clone, author = pickle.loads(pickle.dumps((feed, feed.authors[0])))
    assert clone.authors[0] is author
