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


def test_oversized_read_chunk_is_rejected_before_it_is_converted():
    class Huge:
        def read(self, size=-1):
            return "\ud800" * 100  # converting it would raise UnicodeEncodeError instead

    limits = feedparser_rs.ParserLimits(max_feed_size_bytes=16)
    with pytest.raises(ValueError, match="exceeds maximum"):
        feedparser_rs.parse_with_limits(Huge(), limits=limits)


class SizelessReader:
    def __init__(self, data):
        self.data = data

    def read(self):
        return self.data  # the same document on every call, so it must be called once


def test_read_without_size_argument_is_read_once():
    xml = "<rss version='2.0'><channel><title>T</title></channel></rss>"
    assert feedparser_rs.parse(SizelessReader(xml)).feed.title == "T"
    assert feedparser_rs.parse(SizelessReader(xml.encode())).feed.title == "T"


def test_read_without_size_argument_keeps_the_size_limit():
    limits = feedparser_rs.ParserLimits(max_feed_size_bytes=16)
    with pytest.raises(ValueError, match="exceeds maximum"):
        feedparser_rs.parse_with_limits(SizelessReader(b"x" * 17), limits=limits)


class RaisingSizeRequired:
    def read(self, size):
        raise TypeError("broken inside read")


class RaisingSizeOptional:
    def read(self, size=-1):
        raise TypeError("broken inside read")


class RaisingSizeless:
    def read(self):
        raise TypeError("broken inside read")


@pytest.mark.parametrize("source", [RaisingSizeRequired, RaisingSizeOptional, RaisingSizeless])
def test_type_error_raised_inside_read_is_kept(source):
    with pytest.raises(TypeError, match="broken inside read"):
        feedparser_rs.parse(source())
