"""Acceptance tests for #782: the image mapping has a ``links`` key."""

from typing import Any

import feedparser_rs

RSS = b"""<rss version="2.0"><channel><image><url>http://e.org/i.png</url></image>
</channel></rss>"""


def image_of() -> Any:
    return feedparser_rs.parse(RSS).feed.image


def test_getitem_returns_the_cached_links() -> None:
    image = image_of()

    links = image["links"]

    assert [link.href for link in links] == ["http://e.org/i.png"]
    assert links[0] is image.links[0]


def test_contains_and_get_find_links() -> None:
    image = image_of()

    assert "links" in image
    assert image.get("links")[0] is image.links[0]
    assert image.get("links", "absent")[0] is image.links[0]
    assert image.get("missing", 5) == 5


def test_keys_and_values_include_links() -> None:
    image = image_of()

    values = dict(zip(image.keys(), image.values(), strict=True))

    assert values["links"][0] is image.links[0]


def test_items_pairs_links_with_the_cached_objects() -> None:
    image = image_of()

    assert dict(image.items())["links"][0] is image.links[0]


def test_equality_with_a_dict_ignores_links() -> None:
    assert image_of() == {"href": "http://e.org/i.png"}
