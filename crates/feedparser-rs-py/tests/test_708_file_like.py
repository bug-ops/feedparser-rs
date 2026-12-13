"""#708: `parse` and `parse_with_limits` accept objects with a `read` method."""

import io

import feedparser_rs
import pytest

XML = b"<rss version='2.0'><channel><title>T</title><item><title>a</title></item></channel></rss>"

PARSERS = [feedparser_rs.parse, feedparser_rs.parse_with_limits]


class Chunked:
    def __init__(self, data, step=7):
        self.buffer = io.BytesIO(data)
        self.step = step

    def read(self, size=-1):
        return self.buffer.read(self.step)


class Once:
    def __init__(self, value):
        self.value = value
        self.done = False

    def read(self, size=-1):
        if self.done:
            return type(self.value)()
        self.done = True
        return self.value


@pytest.mark.parametrize("parse", PARSERS)
@pytest.mark.parametrize(
    "source",
    [lambda: io.BytesIO(XML), lambda: Chunked(XML), lambda: io.StringIO(XML.decode())],
    ids=["bytes_io", "short_reads", "string_io"],
)
def test_parse_reads_file_like_objects(parse, source):
    result = parse(source())
    assert result.feed.title == "T"
    assert [e.title for e in result.entries] == ["a"]


def test_parse_leaves_the_object_open():
    source = io.BytesIO(XML)
    feedparser_rs.parse(source)
    assert not source.closed


def test_parse_str_from_read_is_a_document_not_a_url():
    result = feedparser_rs.parse(Once("http://127.0.0.1:9/feed"))
    assert result.entries == []
    assert result.status is None


@pytest.mark.parametrize("value", [123, None], ids=["int", "none"])
def test_parse_non_text_read_result_raises_type_error(value):
    class Bad:
        def read(self, size=-1):
            return value

    with pytest.raises(TypeError):
        feedparser_rs.parse(Bad())


def test_parse_oversize_file_like_fails_like_oversize_bytes():
    limits = feedparser_rs.ParserLimits(max_feed_size_bytes=16)
    with pytest.raises(Exception) as from_bytes:
        feedparser_rs.parse_with_limits(XML, limits=limits)

    class Endless:
        reads = 0

        def read(self, size=-1):
            self.reads += 1
            assert self.reads < 1000, "reading did not stop at the size limit"
            return b"x" * 8

    with pytest.raises(type(from_bytes.value)) as from_object:
        feedparser_rs.parse_with_limits(Endless(), limits=limits)
    assert str(from_object.value) == str(from_bytes.value)
