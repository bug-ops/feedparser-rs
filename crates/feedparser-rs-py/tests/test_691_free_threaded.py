"""#691: concurrent parsing is safe and a free-threaded interpreter keeps the GIL off."""

import sys
import sysconfig
from concurrent.futures import ThreadPoolExecutor

import feedparser_rs
import pytest

XML = (
    "<rss version='2.0'><channel><title>T</title>"
    + "".join(f"<item><title>{i}</title></item>" for i in range(200))
    + "</channel></rss>"
).encode()


def titles(_=None):
    return [e.title for e in feedparser_rs.parse(XML).entries]


def test_concurrent_parse_equals_sequential_parse():
    expected = titles()
    with ThreadPoolExecutor(max_workers=8) as pool:
        assert all(result == expected for result in pool.map(titles, range(64)))


@pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"), reason="free-threaded interpreter only"
)
def test_import_keeps_the_gil_disabled():
    assert not sys._is_gil_enabled()
