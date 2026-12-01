"""Acceptance tests for #635: entry.image from itunes:image."""

import feedparser_rs

ITUNES = 'xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"'
RSS = f'<rss version="2.0" {ITUNES}><channel><item><itunes:image href="https://example.com/e.png"/></item></channel></rss>'
ATOM = f'<feed xmlns="http://www.w3.org/2005/Atom" {ITUNES}><entry><itunes:image href="https://example.com/e.png"/></entry></feed>'


def test_rss_entry_get_image_returns_href_dict():
    r = feedparser_rs.parse(RSS)
    assert r.entries[0].get("image") == {"href": "https://example.com/e.png"}


def test_atom_entry_image_attribute_and_key():
    r = feedparser_rs.parse(ATOM)
    entry = r.entries[0]
    assert entry.image.href == "https://example.com/e.png"
    assert entry["image"]["href"] == "https://example.com/e.png"


def test_image_is_in_the_entry_key_set():
    keys = feedparser_rs.parse(RSS).entries[0].keys()
    assert "image" in keys


def test_entry_without_image_has_none():
    r = feedparser_rs.parse(
        '<rss version="2.0"><channel><item><title>t</title></item></channel></rss>'
    )
    assert r.entries[0].get("image") is None
