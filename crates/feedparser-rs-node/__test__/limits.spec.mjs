// Acceptance tests for #633: ParseOptions.limits.
import assert from 'node:assert';
import { describe, it } from 'node:test';
import { parseWithOptions } from '../index.js';

const rss = (title) => `<rss version="2.0"><channel><title>${title}</title></channel></rss>`;

describe('ParseOptions.limits', () => {
  it('applies maxTextLength', () => {
    const feed = parseWithOptions(rss('a'.repeat(100)), { limits: { maxTextLength: 10 } });
    assert.ok(feed.feed.title.length <= 10);
  });

  it('keeps core defaults for omitted fields', () => {
    const feed = parseWithOptions(rss('a'.repeat(100)), { limits: { maxEntries: 5 } });
    assert.strictEqual(feed.feed.title.length, 100);
  });

  it('applies maxGeoPoints', () => {
    const points = Array.from({ length: 20 }, (_, i) => `${i} ${i}`).join(' ');
    const xml = `<rss version="2.0" xmlns:georss="http://www.georss.org/georss"><channel><title>t</title><item><georss:line>${points}</georss:line></item></channel></rss>`;
    const feed = parseWithOptions(xml, { limits: { maxGeoPoints: 5 } });
    assert.strictEqual(feed.entries[0].where.coordinates.length, 5);
  });

  it('applies maxFeedSizeBytes', () => {
    assert.throws(() =>
      parseWithOptions(rss('a'.repeat(100)), { limits: { maxFeedSizeBytes: 10 } }),
    );
  });

  it('accepts 2**32 on 64-bit platforms', { skip: process.arch.endsWith('32') }, () => {
    const feed = parseWithOptions(rss('t'), { limits: { maxEntries: 2 ** 32 } });
    assert.strictEqual(feed.feed.title, 't');
  });

  for (const [label, value] of [
    ['negative', -1],
    ['fractional', 1.5],
    ['NaN', Number.NaN],
    ['2**53', 2 ** 53],
  ]) {
    it(`rejects a ${label} limit with InvalidArg naming the field`, () => {
      assert.throws(
        () => parseWithOptions(rss('t'), { limits: { maxEntries: value } }),
        (err) =>
          err instanceof Error && err.code === 'InvalidArg' && /maxEntries/.test(err.message),
      );
    });
  }
});
