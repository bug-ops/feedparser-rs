"""#725: every nested result class can be pickled and deep-copied."""

import copy
import pickle
import time
from collections.abc import Callable, Iterator

import feedparser_rs
import pytest

NATIVE = "feedparser_rs._feedparser_rs"

RSS = b"""<rss version="2.0"
 xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
 xmlns:media="http://search.yahoo.com/mrss/"
 xmlns:podcast="https://podcastindex.org/namespace/1.0"
 xmlns:georss="http://www.georss.org/georss"
 xmlns:thr="http://purl.org/syndication/thread/1.0"
 xmlns:sy="http://purl.org/rss/1.0/modules/syndication/">
<channel><title>T</title><link>http://a/</link><description>d</description>
<generator>g</generator><category domain="s">c</category>
<managingEditor>a@b.c (N)</managingEditor>
<image><url>http://a/i</url><title>i</title></image>
<cloud domain="a" port="80" path="/r" registerProcedure="p" protocol="soap"/>
<textInput><title>t</title><description>d</description><name>n</name><link>http://a/q</link></textInput>
<sy:updatePeriod>daily</sy:updatePeriod>
<georss:point>1 2</georss:point>
<itunes:author>A</itunes:author><itunes:owner><itunes:name>O</itunes:name></itunes:owner>
<itunes:category text="Tech"><itunes:category text="Sub"/></itunes:category>
<podcast:guid>g</podcast:guid>
<podcast:funding url="http://a/f">support</podcast:funding>
<podcast:person>P</podcast:person>
<podcast:transcript url="http://a/t" type="text/vtt"/>
<podcast:value type="lightning" method="keysend">
<podcast:valueRecipient name="r" type="node" address="x" split="100"/>
<podcast:valueTimeSplit startTime="1" duration="2">
<podcast:remoteItem feedGuid="f"/></podcast:valueTimeSplit>
</podcast:value>
<podcast:podroll><podcast:remoteItem feedGuid="f"/></podcast:podroll>
<podcast:location geo="geo:1,2">Here</podcast:location>
<podcast:txt purpose="v">x</podcast:txt>
<podcast:updateFrequency rrule="FREQ=WEEKLY">weekly</podcast:updateFrequency>
<podcast:follow url="http://a/follow" platform="p"/>
<podcast:chat server="s" protocol="irc"/>
<item><title>a</title><link>http://a/1</link>
<description>&lt;p&gt;d&lt;/p&gt;</description><category>c</category>
<author>a@b.c (N)</author><source url="http://a/s">S</source>
<enclosure url="http://a/e" type="a/b" length="1"/>
<thr:in-reply-to ref="urn:x" href="http://a/x"/>
<georss:point>3 4</georss:point>
<media:thumbnail url="http://a/th"/><media:content url="http://a/m"/>
<media:credit role="author">C</media:credit>
<media:copyright url="http://a/c">cp</media:copyright>
<media:rating scheme="urn:simple">adult</media:rating>
<itunes:duration>10</itunes:duration>
<podcast:transcript url="http://a/t" type="text/vtt"/>
<podcast:person>P</podcast:person>
<podcast:chapters url="http://a/ch" type="application/json+chapters"/>
<podcast:soundbite startTime="1" duration="2">s</podcast:soundbite>
<podcast:alternateEnclosure type="audio/mpeg">
<podcast:source uri="http://a/alt"/>
<podcast:integrity type="sri" value="sha256-x"/></podcast:alternateEnclosure>
<podcast:location>There</podcast:location>
<podcast:socialInteract uri="http://a/si" protocol="activitypub"/>
<podcast:txt>y</podcast:txt>
<podcast:follow url="http://a/follow"/>
<podcast:chat server="s" protocol="irc"/>
<podcast:value type="lightning" method="keysend">
<podcast:valueRecipient name="r" type="node" address="x" split="100"/>
</podcast:value>
</item></channel></rss>"""

JSON = (
    b'{"version":"https://jsonfeed.org/version/1.1","title":"t",'
    b'"authors":[{"name":"n","_x":{"k":[1]}}],'
    b'"items":[{"id":"1","content_text":"c","authors":[{"name":"m","_y":2}],'
    b'"attachments":[{"url":"http://a/a","mime_type":"a/b","_z":{"n":null}}]}]}'
)

# Result classes that #707 already covers, and the one that is an input rather than a result.
NOT_NESTED = {"FeedParserDict", "FeedMeta", "Entry", "ParserLimits"}

# Registered classes that no getter returns today (getters build plain dicts instead).
UNREACHABLE = {"GeoLocation"}


def is_native_object(value: object) -> bool:
    cls = type(value)
    return cls.__module__ == "feedparser_rs" and not isinstance(value, BaseException)


def walk(value: object) -> Iterator[object]:
    if isinstance(value, dict) and type(value).__module__ == "builtins":
        for item in value.values():
            yield from walk(item)
    elif isinstance(value, list | tuple):
        for item in value:
            yield from walk(item)
    elif is_native_object(value):
        yield value
        for name in dir(value):
            if not name.startswith("_"):
                attr = getattr(value, name)
                if not callable(attr):
                    yield from walk(attr)


def collect() -> dict[str, object]:
    found: dict[str, object] = {}
    for data in (RSS, JSON):
        for value in walk(feedparser_rs.parse(data)):
            found.setdefault(type(value).__name__, value)
    return found


def registered_classes() -> set[str]:
    module = feedparser_rs._feedparser_rs
    return {
        name
        for name in dir(module)
        if isinstance(cls := getattr(module, name), type)
        and cls.__module__ == "feedparser_rs"
        and not issubclass(cls, BaseException)
    }


SAMPLES = collect()
NESTED = sorted(registered_classes() - NOT_NESTED - UNREACHABLE)


def normalize(value: object) -> object:
    if value is None or isinstance(value, bool | int | float | str | bytes):
        return value
    if isinstance(value, time.struct_time):
        return tuple(value)
    if isinstance(value, dict):
        return {k: normalize(v) for k, v in value.items()}
    if isinstance(value, list | tuple):
        return [normalize(v) for v in value]
    return {
        name: normalize(getattr(value, name))
        for name in dir(value)
        if not name.startswith("_") and not callable(getattr(value, name))
    }


ROUND_TRIPS: list[object] = [
    pytest.param(lambda v, p=p: pickle.loads(pickle.dumps(v, protocol=p)), id=f"pickle{p}")
    for p in range(2, pickle.HIGHEST_PROTOCOL + 1)
] + [pytest.param(copy.copy, id="copy"), pytest.param(copy.deepcopy, id="deepcopy")]


def test_sample_feeds_reach_every_nested_class() -> None:
    assert set(NESTED) - set(SAMPLES) == set()


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize("name", NESTED)
def test_nested_round_trip_keeps_type_and_values(
    name: str, round_trip: Callable[[object], object]
) -> None:
    original = SAMPLES[name]
    clone = round_trip(original)
    assert type(clone) is type(original)
    assert normalize(clone) == normalize(original)


def test_issue_reproducer_pickles_the_links_list() -> None:
    feed = feedparser_rs.parse(
        '<rss version="2.0"><channel><item><link>http://a</link></item></channel></rss>'
    )
    links = pickle.loads(pickle.dumps(feed.entries[0].links))
    assert [link.href for link in links] == ["http://a"]


def json_owners() -> dict[str, object]:
    feed = feedparser_rs.parse(JSON)
    return {
        "person": feed.entries[0].authors[0],
        "enclosure": feed.entries[0].enclosures[0],
        "feed_person": feed.feed.authors[0],
    }


@pytest.mark.parametrize("owner", ["person", "enclosure", "feed_person"])
def test_deepcopy_of_a_nested_object_shares_no_mutable_dict(owner: str) -> None:
    original = json_owners()[owner]
    before = dict(original.json_extensions)  # type: ignore[attr-defined]
    original.json_extensions["kept"] = 1  # type: ignore[attr-defined]
    clone = copy.deepcopy(original)
    assert clone.json_extensions == {**before, "kept": 1}  # type: ignore[attr-defined]
    clone.json_extensions["added"] = 1  # type: ignore[attr-defined]
    assert "added" not in original.json_extensions  # type: ignore[attr-defined]


def test_restore_nested_rejects_an_unknown_kind() -> None:
    restore = feedparser_rs._feedparser_rs._restore_nested
    with pytest.raises(ValueError):
        restore("NoSuchClass", b"{}", None)


def test_restore_nested_rejects_an_undecodable_state() -> None:
    person = json_owners()["person"]
    restore, (kind, _state, extensions) = person.__reduce__()  # type: ignore[attr-defined]
    with pytest.raises(ValueError):
        restore(kind, b"not a state", extensions)


LINK_OWNERS = {
    "source": lambda: feedparser_rs.parse(
        b'<feed xmlns="http://www.w3.org/2005/Atom">'
        b'<entry><source><link href="http://a/"/></source></entry></feed>'
    ).entries[0]["source"],
    "image": lambda: feedparser_rs.parse(RSS).feed["image"],
}


@pytest.mark.parametrize("owner", LINK_OWNERS)
def test_unread_links_are_not_in_the_state(owner: str) -> None:
    _, (_, links) = LINK_OWNERS[owner]().__reduce__()  # type: ignore[attr-defined]
    assert links is None


@pytest.mark.parametrize("owner", LINK_OWNERS)
def test_copy_shares_unread_links(owner: str) -> None:
    original = LINK_OWNERS[owner]()
    clone = copy.copy(original)
    assert clone.links[0] is original.links[0]  # type: ignore[attr-defined]


@pytest.mark.parametrize("owner", LINK_OWNERS)
def test_restore_of_a_link_owner_rejects_an_undecodable_state(owner: str) -> None:
    restore, (_, links) = LINK_OWNERS[owner]().__reduce__()  # type: ignore[attr-defined]
    with pytest.raises(ValueError):
        restore(b"not a state", links)
