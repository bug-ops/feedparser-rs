"""Tests for JSON Feed extension objects (underscore-prefixed custom fields)"""

import feedparser_rs


def test_feed_level_extension_captured():
    json = b"""{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "Podcast Feed",
        "_cast": {"subcategory": "Tech News"},
        "items": []
    }"""

    result = feedparser_rs.parse(json)

    assert result.feed.json_extensions["_cast"]["subcategory"] == "Tech News"


def test_item_level_extension_captured():
    json = b"""{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "Podcast Feed",
        "items": [{"id": "1", "_explicit": true}]
    }"""

    result = feedparser_rs.parse(json)

    assert result.entries[0].json_extensions["_explicit"] is True


def test_extensions_absent_are_empty_dict():
    json = b"""{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "Plain Feed",
        "items": [{"id": "1"}]
    }"""

    result = feedparser_rs.parse(json)

    assert result.feed.json_extensions == {}
    assert result.entries[0].json_extensions == {}


def test_json_extensions_in_keys():
    json = b"""{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "Podcast Feed",
        "_cast": {"subcategory": "Tech News"},
        "items": []
    }"""

    result = feedparser_rs.parse(json)

    feed_keys = result.feed.keys()

    assert "json_extensions" in feed_keys


NESTED_FEED = b"""{
    "version": "https://jsonfeed.org/version/1.1",
    "title": "Nested",
    "authors": [{"name": "a", "_x": 1, "_n": {"k": [1, 2]}}],
    "hubs": [{"type": "WebSub", "url": "https://hub.example/", "_h": "hub"}],
    "items": [{
        "id": "1",
        "authors": [{"name": "b", "_y": true}],
        "attachments": [{"url": "https://e.example/a.mp3", "mime_type": "audio/mpeg", "_a": 7}]
    }]
}"""


def test_feed_author_extensions():
    author = feedparser_rs.parse(NESTED_FEED).feed.authors[0]

    assert author.json_extensions == {"_x": 1, "_n": {"k": [1, 2]}}
    assert author["json_extensions"] == {"_x": 1, "_n": {"k": [1, 2]}}
    assert author.get("json_extensions") == author.json_extensions
    assert "json_extensions" in author
    assert author.keys()[-1] == "json_extensions"


def test_entry_author_extensions():
    author = feedparser_rs.parse(NESTED_FEED).entries[0].authors[0]

    assert author.json_extensions == {"_y": True}


def test_attachment_extensions():
    enclosure = feedparser_rs.parse(NESTED_FEED).entries[0].enclosures[0]

    assert enclosure.json_extensions == {"_a": 7}
    assert enclosure["json_extensions"] == {"_a": 7}
    assert enclosure["type"] == "audio/mpeg"


def test_hub_extensions():
    hubs = [
        link
        for link in feedparser_rs.parse(NESTED_FEED).feed.links
        if link.rel == "hub"
    ]

    assert len(hubs) == 1
    assert hubs[0].json_extensions == {"_h": "hub"}


def test_dict_protocol_parity():
    author = feedparser_rs.parse(NESTED_FEED).feed.authors[0]

    assert dict(author.items()) == dict(zip(author.keys(), author.values(), strict=True))
    assert dict(author.items())["name"] == "a"
    assert dict(author.items())["json_extensions"] == author.json_extensions


def test_nested_extensions_empty_for_xml_feed():
    xml = b"""<?xml version="1.0"?><rss version="2.0"><channel><title>t</title>
    <item><title>i</title><author>x@example.com (X)</author>
    <enclosure url="https://e.example/a.mp3" length="1" type="audio/mpeg"/></item>
    </channel></rss>"""

    entry = feedparser_rs.parse(xml).entries[0]

    assert entry.enclosures[0].json_extensions == {}
    assert all(a.json_extensions == {} for a in entry.authors)
