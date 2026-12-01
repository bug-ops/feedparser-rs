"""Acceptance tests for #634: typed fetch exceptions (no network; SSRF-rejected URLs only)."""

import feedparser_rs
import pytest

SUBCLASSES = [
    "HTTPStatusError",
    "BlockedAddressError",
    "TooManyRedirectsError",
    "BodyTooLargeError",
    "InvalidHeaderError",
    "InvalidURLError",
    "TransportError",
]


def test_base_class_is_exported_and_a_runtime_error():
    assert issubclass(feedparser_rs.FetchError, RuntimeError)
    assert "FetchError" in feedparser_rs.__all__


@pytest.mark.parametrize("name", SUBCLASSES)
def test_every_subclass_is_exported_and_derives_from_fetch_error(name):
    cls = getattr(feedparser_rs, name)
    assert issubclass(cls, feedparser_rs.FetchError)
    assert issubclass(cls, RuntimeError)
    assert name in feedparser_rs.__all__


@pytest.mark.parametrize(
    "call",
    [
        lambda: feedparser_rs.parse_url("http://127.0.0.1/feed.xml"),
        lambda: feedparser_rs.parse_url_with_limits(
            "http://10.0.0.1/", limits=feedparser_rs.ParserLimits()
        ),
    ],
)
def test_blocked_address_raises_the_blocked_address_class(call):
    with pytest.raises(feedparser_rs.BlockedAddressError) as info:
        call()
    assert isinstance(info.value, feedparser_rs.FetchError)
    assert info.value.status is None


def test_unparseable_url_raises_invalid_url_error():
    with pytest.raises(feedparser_rs.InvalidURLError) as info:
        feedparser_rs.parse_url("not a url")
    assert info.value.status is None


def test_unsupported_scheme_is_blocked():
    with pytest.raises(feedparser_rs.BlockedAddressError):
        feedparser_rs.parse_url("ftp://example.com/feed")
