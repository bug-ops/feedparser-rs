"""#695: `in`, iteration and `len` on parse results, feeds and entries."""

import feedparser_rs
import pytest

XML = (
    b"<rss version='2.0'><channel><title>T</title><link>http://a/</link>"
    b"<item><title>a</title><description>d</description></item></channel></rss>"
)

SELECTORS = {
    "result": lambda d: d,
    "feed": lambda d: d.feed,
    "entry": lambda d: d.entries[0],
}
PROBES = [
    "title",
    "summary",
    "description",
    "subtitle",
    "feed",
    "entries",
    "channel",
    "items",
    "bozo",
    "href",
    "enclosures",
    "nonexistent",
    "",
]


@pytest.fixture(params=SELECTORS)
def target(request):
    return SELECTORS[request.param](feedparser_rs.parse(XML))


def test_contains_matches_get(target):
    for key in PROBES:
        assert (key in target) == (target.get(key) is not None), key


@pytest.mark.parametrize("key", [0, 1.5, None, b"title"])
def test_contains_non_str_key_is_false(target, key):
    assert key not in target


def test_iter_and_len_match_keys(target):
    keys = list(target.keys())
    assert keys
    assert list(target) == keys
    assert len(target) == len(keys)


def test_result_keys_values_items_cover_present_fields():
    result = feedparser_rs.parse(XML)
    keys = list(result.keys())
    assert {"feed", "entries", "bozo"} <= set(keys)
    assert all(result.get(key) is not None for key in keys)
    assert len(list(result.values())) == len(keys)
    assert [key for key, _ in result.items()] == keys
