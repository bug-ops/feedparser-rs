// Acceptance tests for #635: Entry.image from itunes:image.
import assert from 'node:assert';
import { describe, it } from 'node:test';
import { parse } from '../index.js';

const ITUNES = 'xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"';

describe('entry.image', () => {
  it('is set from an RSS item itunes:image', () => {
    const feed = parse(
      `<rss version="2.0" ${ITUNES}><channel><item><itunes:image href="https://example.com/e.png"/></item></channel></rss>`,
    );
    assert.strictEqual(feed.entries[0].image.url, 'https://example.com/e.png');
  });

  it('is set from an Atom entry itunes:image', () => {
    const feed = parse(
      `<feed xmlns="http://www.w3.org/2005/Atom" ${ITUNES}><entry><itunes:image href="https://example.com/e.png"/></entry></feed>`,
    );
    assert.strictEqual(feed.entries[0].image.url, 'https://example.com/e.png');
  });

  it('is absent without an image', () => {
    const feed = parse('<rss version="2.0"><channel><item><title>t</title></item></channel></rss>');
    assert.ok(feed.entries[0].image == null);
  });
});
