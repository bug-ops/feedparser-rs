"""Acceptance tests for already decoded `str` input (#564) and the size pre-check (#577)."""

import feedparser_rs
import pytest

TITLE = "héllo wörld"


def declared_rss(label: str) -> str:
    return (
        f'<?xml version="1.0" encoding="{label}"?>'
        f'<rss version="2.0"><channel><title>{TITLE}</title></channel></rss>'
    )


def small(max_bytes: int = 1000) -> feedparser_rs.ParserLimits:
    return feedparser_rs.ParserLimits(max_feed_size_bytes=max_bytes)


@pytest.mark.parametrize("label", ["gbk", "euc-kr", "shift_jis", "iso-8859-1", "utf-16"])
def test_parse_str_ignores_declared_encoding(label: str) -> None:
    for result in (
        feedparser_rs.parse(declared_rss(label)),
        feedparser_rs.parse_with_limits(declared_rss(label), limits=small()),
    ):
        assert result.feed.title == TITLE
        assert result.encoding == "utf-8"
        assert not result.bozo


@pytest.mark.parametrize(
    "source",
    [
        # code points exceed the limit
        "x" * 2000,
        # code points are under the limit, UTF-8 bytes exceed it
        "é" * 600,
        b"x" * 2000,
        bytearray(b"x" * 2000),
        memoryview(b"x" * 2000),
    ],
    ids=["str-code-points", "str-utf8-bytes", "bytes", "bytearray", "memoryview"],
)
def test_parse_with_limits_rejects_oversized_input(source: object) -> None:
    with pytest.raises(ValueError, match="exceeds maximum"):
        feedparser_rs.parse_with_limits(source, limits=small())


# Guard (passes before the change): the pre-check must not apply to URLs.
def test_url_longer_than_limit_is_not_rejected_by_size_check() -> None:
    url = "http://localhost/" + "a" * 100
    with pytest.raises(Exception) as error:
        feedparser_rs.parse_with_limits(url, limits=small(10))
    assert "exceeds maximum" not in str(error.value)


def test_parse_str_with_lone_surrogate_raises_unicode_error() -> None:
    with pytest.raises(UnicodeEncodeError):
        feedparser_rs.parse("<rss>\udcff</rss>")
