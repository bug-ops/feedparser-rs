"""Holdout acceptance tests for #764."""

import copy
import pickle

import feedparser_rs

ATOM = b"""<feed xmlns="http://www.w3.org/2005/Atom" xmlns:georss="http://www.georss.org/georss">
<entry><source><link href="http://a/"/></source><georss:point>1 2</georss:point></entry></feed>"""


def test_copy_of_a_source_shares_its_links() -> None:
    source = feedparser_rs.parse(ATOM).entries[0].source
    clone = copy.copy(source)
    assert clone.links[0] is source.links[0]


def test_copy_of_a_feed_shares_an_unread_image() -> None:
    d = feedparser_rs.parse(
        b"<rss version='2.0'><channel><image><url>http://a/i</url></image></channel></rss>"
    )
    feed = d.feed
    clone = copy.copy(feed)
    clone.image.links[0].json_extensions["y"] = 1
    assert feed.image.links[0].json_extensions == {"y": 1}


def test_pickle_keeps_a_parent_and_its_source_together() -> None:
    entry = feedparser_rs.parse(ATOM).entries[0]
    clone, where = pickle.loads(pickle.dumps((entry, entry.where)))
    assert clone.where is where
    assert clone.source is clone.source
