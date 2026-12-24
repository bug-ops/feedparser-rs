"""Acceptance tests for #764: the remaining getters hand out one object per parent."""

import copy
import pickle
from collections.abc import Callable
from typing import Any

import feedparser_rs
import pytest

RSS = b"""<rss version="2.0" xmlns:georss="http://www.georss.org/georss"
 xmlns:media="http://search.yahoo.com/mrss/"
 xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
 xmlns:thr="http://purl.org/syndication/thread/1.0">
<channel><title>T</title><image><url>http://a/i</url><title>i</title></image>
<georss:point>1 2</georss:point><media:rating scheme="urn:simple">adult</media:rating>
<item><title>a</title><itunes:image href="http://a/it"/><source url="http://a/s">S</source>
<thr:in-reply-to ref="urn:x" href="http://a/x"/><georss:point>3 4</georss:point>
<media:rating scheme="urn:simple">adult</media:rating></item></channel></rss>"""

ATOM = b"""<feed xmlns="http://www.w3.org/2005/Atom">
<entry><source><link href="http://a/"/></source></entry></feed>"""

# Any: the extension module ships no type stubs.
Owner = Callable[[Any], Any]


def feed_of(document: Any) -> Any:
    return document.feed


def entry_of(document: Any) -> Any:
    return document.entries[0]


CHILDREN = [
    pytest.param(RSS, feed_of, "image", id="feed-image"),
    pytest.param(RSS, feed_of, "where", id="feed-where"),
    pytest.param(RSS, feed_of, "media_rating", id="feed-media_rating"),
    pytest.param(RSS, entry_of, "image", id="entry-image"),
    pytest.param(RSS, entry_of, "where", id="entry-where"),
    pytest.param(RSS, entry_of, "media_rating", id="entry-media_rating"),
    pytest.param(RSS, entry_of, "source", id="entry-source"),
    pytest.param(RSS, entry_of, "thr_in-reply-to", id="entry-first-reply"),
]


@pytest.mark.parametrize(("data", "owner", "name"), CHILDREN)
def test_getter_returns_the_same_object(data: bytes, owner: Owner, name: str) -> None:
    parent = owner(feedparser_rs.parse(data))
    first = parent[name]
    assert first is not None

    assert parent[name] is first
    assert parent.get(name) is first


def test_source_links_edit_persists() -> None:
    d = feedparser_rs.parse(ATOM)
    d.entries[0].source.links[0].json_extensions["y"] = 1
    assert "y" in d.entries[0].source.links[0].json_extensions


@pytest.mark.parametrize("owner", [feed_of, entry_of])
def test_image_links_edit_persists(owner: Owner) -> None:
    d = feedparser_rs.parse(RSS)
    owner(d).image.links[0].json_extensions["y"] = 1
    assert owner(d).image.links[0].json_extensions == {"y": 1}


@pytest.mark.parametrize(("data", "owner", "name"), CHILDREN)
def test_copy_shares_a_child_that_was_not_read_before(data: bytes, owner: Owner, name: str) -> None:
    original = owner(feedparser_rs.parse(data))
    clone = copy.copy(original)
    assert clone[name] is original[name]


@pytest.mark.parametrize(
    "child",
    [
        pytest.param(lambda e: e.links[0], id="link"),
        pytest.param(lambda e: e.authors[0], id="author"),
        pytest.param(lambda e: e.title_detail, id="title_detail"),
    ],
)
def test_copy_shares_an_unread_list_or_detail(child: Owner) -> None:
    original = entry_of(
        feedparser_rs.parse(
            b"""<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>e</title>
<link href="http://a/"/><author><name>a</name></author></entry></feed>"""
        )
    )
    clone = copy.copy(original)
    assert child(clone) is child(original)


@pytest.mark.parametrize(
    "round_trip",
    [
        pytest.param(lambda o: pickle.loads(pickle.dumps(o)), id="pickle"),
        pytest.param(copy.deepcopy, id="deepcopy"),
    ],
)
def test_round_trip_keeps_an_edit_of_a_source_link(round_trip: Callable[[Any], Any]) -> None:
    entry = entry_of(feedparser_rs.parse(ATOM))
    entry.source.links[0].json_extensions["y"] = 1
    clone = round_trip(entry)
    assert clone.source.links[0].json_extensions == {"y": 1}
    clone.source.links[0].json_extensions["z"] = 2
    assert "z" not in entry.source.links[0].json_extensions


@pytest.mark.parametrize("owner", [feed_of, entry_of])
def test_round_trip_keeps_an_edit_of_where(owner: Owner) -> None:
    parent = owner(feedparser_rs.parse(RSS))
    parent.where["kept"] = 1
    clone = pickle.loads(pickle.dumps(parent))
    assert clone.where["kept"] == 1
    assert clone.where is clone.where
