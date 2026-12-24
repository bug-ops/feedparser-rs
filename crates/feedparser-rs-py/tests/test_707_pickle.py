"""#707: parse results, feeds and entries can be pickled and deep-copied."""

import copy
import pickle
import time

import feedparser_rs
import pytest

RSS = b"""<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
 xmlns:media="http://search.yahoo.com/mrss/"><channel><title>T</title><link>http://a/</link>
<image><url>http://a/i</url></image><itunes:author>A</itunes:author>
<item><title>a</title><description>&lt;p&gt;d&lt;/p&gt;</description><category>c</category>
<author>a@b.c (N)</author><pubDate>Mon, 06 Sep 2021 12:00:00 GMT</pubDate>
<enclosure url="http://a/e" type="a/b" length="1"/><media:thumbnail url="http://a/t"/>
</item></channel></rss>"""

JSON = (
    b'{"version":"https://jsonfeed.org/version/1.1","title":"t","_x":{"k":[1]},'
    b'"items":[{"id":"1","content_text":"c","_y":{"n":null}}]}'
)


DICTS = b"""<rss version="2.0" xmlns:georss="http://www.georss.org/georss"
 xmlns:media="http://search.yahoo.com/mrss/" xmlns:thr="http://purl.org/syndication/thread/1.0">
<channel><title>T</title><georss:point>1 2</georss:point><media:rating>adult</media:rating>
<item><georss:point>3 4</georss:point><thr:in-reply-to ref="urn:x"/></item></channel></rss>"""


def normalize(value):
    if value is None or isinstance(value, (bool, int, float, str, bytes)):
        return value
    if isinstance(value, time.struct_time):
        return tuple(value)
    if isinstance(value, dict):
        return {k: normalize(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [normalize(v) for v in value]
    if hasattr(value, "keys"):
        return {k: normalize(value[k]) for k in value.keys()}  # noqa: SIM118
    return {
        name: normalize(getattr(value, name))
        for name in dir(value)
        if not name.startswith("_") and not callable(getattr(value, name))
    }


ROUND_TRIPS = [
    pytest.param(lambda v, p=p: pickle.loads(pickle.dumps(v, protocol=p)), id=f"pickle{p}")
    for p in range(2, pickle.HIGHEST_PROTOCOL + 1)
] + [pytest.param(copy.copy, id="copy"), pytest.param(copy.deepcopy, id="deepcopy")]


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize("data", [RSS, JSON], ids=["rss", "json"])
def test_round_trip_keeps_type_and_values(data, round_trip):
    result = feedparser_rs.parse(data)
    for original in (result, result.feed, result.entries[0]):
        clone = round_trip(original)
        assert type(clone) is type(original)
        assert normalize(clone) == normalize(original)
    assert normalize(round_trip(result).namespaces) == normalize(result.namespaces)


def test_deepcopy_shares_no_mutable_dict():
    result = feedparser_rs.parse(JSON)
    clone = copy.deepcopy(result)
    clone.entries[0].json_extensions["added"] = 1
    clone.feed.json_extensions["added"] = 1
    assert "added" not in result.entries[0].json_extensions
    assert "added" not in result.feed.json_extensions


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
def test_round_trip_keeps_url_fetch_fields(round_trip):
    # `parse_url` refuses local addresses, so the fetch fields are set through the restorer.
    restore, (feed, entries, namespaces, _, scalars) = feedparser_rs.parse(RSS).__reduce__()
    headers = {"content-type": "application/rss+xml", "etag": '"v1"'}
    fetch = (301, "http://a/feed", '"v1"', "Mon, 06 Sep 2021 12:00:00 GMT")
    fetched = restore(feed, entries, namespaces, headers, (*scalars[:4], *fetch))
    clone = round_trip(fetched)
    assert (clone.status, clone.href, clone.etag, clone.modified) == fetch
    assert clone.headers == headers
    assert clone["status"] == 301


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize(
    ("owner", "name"),
    [
        ("feed", "where"),
        ("feed", "media_rating"),
        ("entry", "where"),
        ("entry", "thr_in-reply-to"),
    ],
)
def test_round_trip_keeps_an_edit_of_a_dict_child(owner, name, round_trip):
    result = feedparser_rs.parse(DICTS)
    parent = result.feed if owner == "feed" else result.entries[0]
    parent[name]["kept"] = 1
    assert round_trip(parent)[name]["kept"] == 1
