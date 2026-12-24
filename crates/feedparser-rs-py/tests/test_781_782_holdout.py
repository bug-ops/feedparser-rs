"""Holdout tests for #781 and #782."""

import copy
from typing import Any

import feedparser_rs

ATOM = b"""<feed xmlns="http://www.w3.org/2005/Atom"><entry>
<source><link href="http://s.org/"/></source>
<link href="http://a.org/"/><contributor><name>C</name></contributor></entry></feed>"""

RSS = b"""<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><image><url>http://e.org/i.png</url><title>t</title></image>
<item><itunes:image href="http://e.org/e.png"/></item></channel></rss>"""


def test_copy_of_nested_link_and_contributor_shares_unread_dict() -> None:
    entry: Any = feedparser_rs.parse(ATOM).entries[0]
    for original in [entry.source.links[0], entry.contributors[0]]:
        clone = copy.copy(original)
        second = copy.copy(clone)

        second.json_extensions["k"] = 1

        assert original.json_extensions == {"k": 1}
        assert clone.json_extensions is original.json_extensions


def test_entry_image_has_links_key() -> None:
    image: Any = feedparser_rs.parse(RSS).entries[0].image

    assert "links" in image
    assert image["links"][0] is image.links[0]


def test_links_edit_through_the_key_persists() -> None:
    d: Any = feedparser_rs.parse(RSS)

    d.feed.image["links"][0].json_extensions["y"] = 1

    assert d.feed.image.links[0].json_extensions == {"y": 1}
