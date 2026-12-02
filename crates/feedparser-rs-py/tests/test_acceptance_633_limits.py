"""Acceptance tests for #633: complete, keyword-only ParserLimits with core defaults."""

import feedparser_rs
import pytest

LIMIT_FIELDS = [
    "max_entries",
    "max_links_per_feed",
    "max_links_per_entry",
    "max_authors",
    "max_contributors",
    "max_tags",
    "max_content_blocks",
    "max_enclosures",
    "max_namespaces",
    "max_nesting_depth",
    "max_html_nesting_depth",
    "max_text_length",
    "max_feed_size_bytes",
    "max_attribute_length",
    "max_podcast_soundbites",
    "max_podcast_transcripts",
    "max_podcast_funding",
    "max_podcast_persons",
    "max_value_recipients",
    "max_podcast_alternate_enclosures",
    "max_podcast_alternate_enclosure_sources",
    "max_podcast_podroll",
    "max_podcast_social_interact",
    "max_podcast_txt",
    "max_podcast_follow",
    "max_podcast_chat",
    "max_podcast_value_time_splits",
    "max_json_extensions",
    "max_json_extension_memory_bytes",
    "max_geo_points",
]

DEFAULT_FEED_SIZE = 104857600


def test_default_feed_size_matches_core_default():
    assert feedparser_rs.ParserLimits().max_feed_size_bytes == DEFAULT_FEED_SIZE


@pytest.mark.parametrize("field", LIMIT_FIELDS)
def test_every_core_limit_is_settable_by_keyword_and_readable(field):
    limits = feedparser_rs.ParserLimits(**{field: 7})
    assert getattr(limits, field) == 7
    others = [f for f in LIMIT_FIELDS if f != field]
    defaults = feedparser_rs.ParserLimits()
    assert all(getattr(limits, f) == getattr(defaults, f) for f in others)


def test_omitted_limits_equal_the_defaults_without_an_object():
    xml = "<rss version='2.0'><channel><title>" + "a" * 50 + "</title></channel></rss>"
    explicit = feedparser_rs.parse_with_limits(xml, limits=feedparser_rs.ParserLimits())
    implicit = feedparser_rs.parse_with_limits(xml)
    assert explicit.feed.title == implicit.feed.title
    assert explicit.bozo == implicit.bozo


def test_text_length_limit_reaches_the_parser():
    xml = "<rss version='2.0'><channel><title>" + "a" * 100 + "</title></channel></rss>"
    d = feedparser_rs.parse_with_limits(xml, limits=feedparser_rs.ParserLimits(max_text_length=10))
    assert len(d.feed.title) <= 10


def test_presets_exist_and_match_core():
    strict = feedparser_rs.ParserLimits.strict()
    permissive = feedparser_rs.ParserLimits.permissive()
    assert strict.max_entries == 1_000
    assert strict.max_feed_size_bytes == 10 * 1024 * 1024
    assert permissive.max_entries == 100_000


def test_positional_arguments_are_rejected():
    with pytest.raises(TypeError):
        feedparser_rs.ParserLimits(10)


def test_unknown_keyword_is_rejected():
    with pytest.raises(TypeError):
        feedparser_rs.ParserLimits(max_nothing=1)


@pytest.mark.parametrize("value", [-1, 2**64])
def test_out_of_range_value_raises_overflow_error(value):
    with pytest.raises(OverflowError):
        feedparser_rs.ParserLimits(max_entries=value)
