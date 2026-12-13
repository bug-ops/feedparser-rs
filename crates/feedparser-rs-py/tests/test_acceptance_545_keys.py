"""Behaviour pinning for #545: keys(), __getitem__ and alias lookup must not change."""

import time

import feedparser_rs
import pytest

RSS = b"""<?xml version="1.0"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
 xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:georss="http://www.georss.org/georss">
<channel><title>T</title><link>http://example.com/</link><description>D</description>
<language>en</language><copyright>C</copyright><ttl>60</ttl>
<pubDate>Sat, 14 Dec 2024 10:30:00 +0000</pubDate>
<itunes:author>A</itunes:author><itunes:explicit>no</itunes:explicit>
<item><title>I</title><link>http://example.com/1</link><description>S</description>
<guid>g1</guid><pubDate>Sat, 14 Dec 2024 10:30:00 +0000</pubDate>
<itunes:duration>10</itunes:duration><dc:creator>cr</dc:creator>
<georss:point>45.0 -71.0</georss:point></item></channel></rss>"""

EMPTY = b'<rss version="2.0"><channel><item></item></channel></rss>'

FEED_KEYS = [
    "title", "title_detail", "link", "links", "subtitle", "subtitle_detail",
    "updated", "updated_parsed", "published", "published_parsed", "author",
    "author_detail", "authors", "contributors", "language", "rights", "rights_detail", "tags",
    "ttl", "itunes", "media_thumbnail", "media_content", "skiphours",
    "skipdays", "json_extensions",
]  # fmt: skip

ENTRY_KEYS = [
    "id", "title", "title_detail", "link", "links", "summary", "summary_detail",
    "content", "published", "published_parsed", "updated", "updated_parsed",
    "author", "author_detail", "authors", "contributors", "tags", "enclosures", "itunes",
    "podcast_transcripts", "podcast_persons", "where", "dc_creator", "dc_subject",
    "media_thumbnail", "media_content", "media_credit", "thr_in_reply_to",
    "guidislink", "json_extensions",
]  # fmt: skip

# Every name __getitem__ accepts, whether or not keys() lists it.
FEED_NAMES = """title title_detail link links subtitle subtitle_detail summary summary_detail
updated updated_parsed published published_parsed author author_detail authors contributors
publisher publisher_detail language rights rights_detail generator generator_detail image icon
logo tags id ttl docs itunes itunes_author itunes_explicit itunes_image itunes_block
itunes_complete itunes_type podcast license syndication sy_updateperiod sy_updatefrequency
sy_updatebase dc_creator dc_publisher dc_rights where where_ geo_lat geo_long next_url
media_thumbnail media_content media_rating media_keywords cloud textinput skiphours skipdays
json_extensions""".split()  # noqa: SIM905

ENTRY_NAMES = """id title title_detail subtitle subtitle_detail link links summary
summary_detail content published published_parsed updated updated_parsed created created_parsed
expired expired_parsed author author_detail authors contributors publisher publisher_detail tags
enclosures comments source itunes itunes_author itunes_duration itunes_episode itunes_season
itunes_explicit itunes_episodetype itunes_image itunes_title podcast_transcripts podcast_persons
license where where_ geo_lat geo_long dc_creator dc_date dc_date_parsed slash_comments
slash_hit_parade wfw_commentrss rights rights_detail copyright copyright_detail dc_rights
dc_subject media_thumbnail media_content media_credit media_copyright media_rating
media_keywords media_description media_title podcast thr_in_reply_to thr_total guidislink
language external_url json_extensions""".split()  # noqa: SIM905


def targets():
    parsed = feedparser_rs.parse(RSS)
    return {"feed": parsed.feed, "entry": parsed.entries[0]}


def comparable(value):
    """Binding objects are rebuilt per access, so compare their rendering."""
    if value is None or isinstance(value, (str, int, float, time.struct_time)):
        return value
    if isinstance(value, list):
        return [comparable(item) for item in value]
    if isinstance(value, dict):
        return {key: comparable(item) for key, item in value.items()}
    return type(value).__name__


@pytest.mark.parametrize(("kind", "expected"), [("feed", FEED_KEYS), ("entry", ENTRY_KEYS)])
def test_keys_lists_exact_names_in_order(kind, expected):
    assert targets()[kind].keys() == expected


@pytest.mark.parametrize("kind", ["feed", "entry"])
def test_values_and_items_agree_with_getitem_and_attributes(kind):
    obj = targets()[kind]
    keys = obj.keys()
    by_key = [comparable(obj[key]) for key in keys]

    assert [comparable(value) for value in obj.values()] == by_key
    assert [(key, comparable(value)) for key, value in obj.items()] == list(
        zip(keys, by_key, strict=True)
    )
    assert [comparable(getattr(obj, key)) for key in keys] == by_key
    assert [comparable(obj.get(key)) for key in keys] == by_key


@pytest.mark.parametrize(("kind", "names"), [("feed", FEED_NAMES), ("entry", ENTRY_NAMES)])
@pytest.mark.parametrize("data", [RSS, EMPTY], ids=["rich", "empty"])
def test_getitem_accepts_every_known_name(kind, names, data):
    parsed = feedparser_rs.parse(data)
    obj = parsed.feed if kind == "feed" else parsed.entries[0]
    for name in names:
        obj[name]


@pytest.mark.parametrize("kind", ["feed", "entry"])
def test_getitem_where_underscore_matches_where(kind):
    obj = targets()[kind]
    assert comparable(obj["where_"]) == comparable(obj["where"])


@pytest.mark.parametrize(
    ("kind", "alias", "target"),
    [
        ("feed", "description", "subtitle"),
        ("feed", "description_detail", "subtitle_detail"),
        ("feed", "tagline", "subtitle"),
        ("feed", "tagline_detail", "subtitle_detail"),
        ("feed", "info", "subtitle"),
        ("feed", "info_detail", "subtitle_detail"),
        ("feed", "copyright", "rights"),
        ("feed", "modified", "updated"),
        ("feed", "modified_parsed", "updated_parsed"),
        ("feed", "date", "updated"),
        ("feed", "date_parsed", "updated_parsed"),
        ("feed", "url", "link"),
        ("entry", "guid", "id"),
        ("entry", "description", "summary"),
        ("entry", "description_detail", "summary_detail"),
        ("entry", "issued", "published"),
        ("entry", "issued_parsed", "published_parsed"),
        ("entry", "modified", "updated"),
        ("entry", "modified_parsed", "updated_parsed"),
        ("entry", "date", "updated"),
        ("entry", "date_parsed", "updated_parsed"),
    ],
)
def test_alias_resolves_by_item_attribute_and_get(kind, alias, target):
    obj = targets()[kind]
    expected = comparable(obj[target])
    assert expected is not None
    assert comparable(obj[alias]) == expected
    assert comparable(getattr(obj, alias)) == expected
    assert comparable(obj.get(alias)) == expected


@pytest.mark.parametrize("alias", ["date", "date_parsed"])
def test_feed_date_alias_falls_back_to_published(alias):
    data = b"""<feed xmlns="http://www.w3.org/2005/Atom">
    <published>2024-01-01T00:00:00Z</published></feed>"""
    feed = feedparser_rs.parse(data).feed
    target = alias.replace("date", "published")
    assert feed[alias.replace("date", "updated")] is None
    assert feed[target] is not None
    assert feed[alias] == feed[target]
    assert getattr(feed, alias) == feed[target]


@pytest.mark.parametrize("alias", ["date", "date_parsed"])
def test_entry_date_alias_falls_back_to_published(alias):
    data = b"""<rss version="2.0"><channel><item>
    <pubDate>Sat, 14 Dec 2024 10:30:00 +0000</pubDate></item></channel></rss>"""
    entry = feedparser_rs.parse(data).entries[0]
    target = alias.replace("date", "published")
    assert entry[alias] == entry[target]
    assert getattr(entry, alias) == entry[target]


@pytest.mark.parametrize(
    ("kind", "class_name", "name"),
    [
        ("feed", "FeedMeta", "no_such_field"),
        ("feed", "FeedMeta", "guid"),
        ("entry", "Entry", "no_such_field"),
        ("entry", "Entry", "url"),
        ("entry", "Entry", "tagline"),
    ],
)
def test_unknown_name_error_messages(kind, class_name, name):
    obj = targets()[kind]

    with pytest.raises(KeyError) as key_error:
        obj[name]
    assert key_error.value.args == (f"'{name}'",)

    with pytest.raises(AttributeError) as attribute_error:
        getattr(obj, name)
    assert str(attribute_error.value) == f"'{class_name}' object has no attribute '{name}'"

    assert obj.get(name, "fallback") == "fallback"


@pytest.mark.parametrize(
    ("kind", "class_name", "alias"),
    [
        ("feed", "FeedMeta", "modified"),
        ("entry", "Entry", "guid"),
        ("entry", "Entry", "date"),
    ],
)
def test_alias_without_value_error_messages(kind, class_name, alias):
    parsed = feedparser_rs.parse(EMPTY)
    obj = parsed.feed if kind == "feed" else parsed.entries[0]

    with pytest.raises(KeyError) as key_error:
        obj[alias]
    assert key_error.value.args == (f"'{alias}'",)

    with pytest.raises(AttributeError) as attribute_error:
        getattr(obj, alias)
    assert str(attribute_error.value) == f"'{class_name}' object has no attribute '{alias}'"
