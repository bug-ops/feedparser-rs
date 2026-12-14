"""#725: classes that getters return but the module does not expose pickle too."""

from collections.abc import Callable

import feedparser_rs
import pytest
from test_725_nested_pickle import (
    NOT_NESTED,
    ROUND_TRIPS,
    SAMPLES,
    json_owners,
    normalize,
    registered_classes,
)

UNREGISTERED = sorted(set(SAMPLES) - registered_classes() - NOT_NESTED)

JSON = (
    b'{"version":"https://jsonfeed.org/version/1.1","title":"t",'
    b'"hubs":[{"type":"WebSub","url":"http://a/h","_h":{"k":1}}],'
    b'"items":[{"id":"1","content_text":"c","authors":[{"name":"m","_y":2}],'
    b'"attachments":[{"url":"http://a/a","mime_type":"a/b","_z":[null]}]}]}'
)

FRESH: dict[str, tuple[Callable[[], object], dict[str, object]]] = {
    "link": (
        lambda: next(x for x in feedparser_rs.parse(JSON).feed.links if x.href == "http://a/h"),
        {"_h": {"k": 1}},
    ),
    "person": (lambda: feedparser_rs.parse(JSON).entries[0].authors[0], {"_y": 2}),
    "enclosure": (lambda: feedparser_rs.parse(JSON).entries[0].enclosures[0], {"_z": [None]}),
}


def test_unregistered_classes_are_the_expected_ones() -> None:
    assert UNREGISTERED == [
        "Content",
        "Enclosure",
        "Generator",
        "Image",
        "Link",
        "Person",
        "Source",
        "SyndicationMeta",
        "Tag",
        "TextConstruct",
    ]


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize("name", UNREGISTERED)
def test_unregistered_round_trip_keeps_type_and_values(
    name: str, round_trip: Callable[[object], object]
) -> None:
    original = SAMPLES[name]
    clone = round_trip(original)
    assert type(clone) is type(original)
    assert normalize(clone) == normalize(original)


@pytest.mark.parametrize("round_trip", ROUND_TRIPS)
@pytest.mark.parametrize("owner", FRESH)
def test_round_trip_before_json_extensions_is_read(
    owner: str, round_trip: Callable[[object], object]
) -> None:
    fresh, expected = FRESH[owner]
    original = fresh()
    clone = round_trip(original)
    assert clone.json_extensions == expected  # type: ignore[attr-defined]


@pytest.mark.parametrize("owner", FRESH)
def test_unread_json_extensions_travel_in_the_state_only(owner: str) -> None:
    fresh, _ = FRESH[owner]
    _, (_, _, extensions) = fresh().__reduce__()  # type: ignore[misc]
    assert extensions is None


def test_restore_nested_rejects_extensions_for_a_class_without_them() -> None:
    tag = SAMPLES["Tag"]
    restore, (kind, state, _) = tag.__reduce__()  # type: ignore[misc]
    with pytest.raises(ValueError):
        restore(kind, state, {})


def test_person_with_read_extensions_still_carries_the_dict() -> None:
    person = json_owners()["person"]
    person.json_extensions  # type: ignore[attr-defined] # noqa: B018
    _, (_, _, extensions) = person.__reduce__()  # type: ignore[misc]
    assert extensions == person.json_extensions  # type: ignore[attr-defined]
