"""#674: json_extensions of person, link and enclosure is one dict per object."""

import feedparser_rs
import pytest

FEED = b"""{
    "version": "https://jsonfeed.org/version/1.1",
    "title": "t",
    "authors": [{"name": "a", "_x": 1}],
    "hubs": [{"type": "WebSub", "url": "https://hub.example/", "_h": "hub"}],
    "items": [{
        "id": "1",
        "attachments": [{"url": "https://e.example/a.mp3", "mime_type": "audio/mpeg", "_a": 7}]
    }]
}"""


def _person():
    return feedparser_rs.parse(FEED).feed.authors[0]


def _link():
    return next(link for link in feedparser_rs.parse(FEED).feed.links if link.rel == "hub")


def _enclosure():
    return feedparser_rs.parse(FEED).entries[0].enclosures[0]


@pytest.mark.parametrize("make", [_person, _link, _enclosure])
def test_json_extensions_identity_and_mutation(make):
    obj = make()
    extensions = obj.json_extensions

    assert obj.json_extensions is extensions
    assert obj["json_extensions"] is extensions

    extensions["y"] = 2

    assert obj.json_extensions["y"] == 2
