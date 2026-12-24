"""Acceptance tests for #781: a copy shares json_extensions whether or not the dict was read."""

import copy
from collections.abc import Callable
from typing import Any

import feedparser_rs
import pytest

RSS = b"""<rss version="2.0"><channel><item>
<link>http://a.org/</link><author>a@a.org (A)</author>
<enclosure url="http://a.org/e.mp3" type="audio/mpeg" length="1"/>
</item></channel></rss>"""

# Any: the extension module ships no type stubs.
Child = Callable[[Any], Any]

CHILDREN = [
    pytest.param(lambda entry: entry.links[0], id="link"),
    pytest.param(lambda entry: entry.authors[0], id="person"),
    pytest.param(lambda entry: entry.enclosures[0], id="enclosure"),
]


def original_of(child: Child) -> Any:
    return child(feedparser_rs.parse(RSS).entries[0])


@pytest.mark.parametrize("child", CHILDREN)
def test_copy_edit_shows_in_original_when_dict_was_not_read(child: Child) -> None:
    original = original_of(child)
    clone = copy.copy(original)

    clone.json_extensions["k"] = 1

    assert original.json_extensions == {"k": 1}


@pytest.mark.parametrize("child", CHILDREN)
def test_copy_sees_original_edit_when_dict_was_not_read(child: Child) -> None:
    original = original_of(child)
    clone = copy.copy(original)

    original.json_extensions["k"] = 1

    assert clone.json_extensions == {"k": 1}
    assert clone["json_extensions"] is original["json_extensions"]


@pytest.mark.parametrize("child", CHILDREN)
def test_deepcopy_stays_independent(child: Child) -> None:
    original = original_of(child)
    clone = copy.deepcopy(original)

    clone.json_extensions["k"] = 1

    assert original.json_extensions == {}
