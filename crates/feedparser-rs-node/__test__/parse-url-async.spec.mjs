// Acceptance tests for #636 and the Node half of #634. No network: SSRF-rejected URLs only.
import assert from 'node:assert';
import { describe, it } from 'node:test';
import { parseUrl, parseUrlWithOptions } from '../index.js';

describe('parseUrl is asynchronous', () => {
  it('returns a Promise and defers the rejection past the current tick', async () => {
    const pending = parseUrl('http://127.0.0.1/');
    assert.ok(pending instanceof Promise);
    let settled = false;
    pending.catch(() => {
      settled = true;
    });
    await new Promise((resolve) => setImmediate(resolve));
    await assert.rejects(pending);
    assert.strictEqual(settled, true);
  });

  it('parseUrlWithOptions returns a Promise too', async () => {
    const pending = parseUrlWithOptions('http://127.0.0.1/', null, null, null, {
      limits: { maxEntries: 5 },
    });
    assert.ok(pending instanceof Promise);
    await assert.rejects(pending);
  });
});

describe('fetch errors carry a name and a per-variant code', () => {
  const cases = [
    ['http://127.0.0.1/', 'ERR_BLOCKED_ADDRESS'],
    ['http://10.0.0.1/', 'ERR_BLOCKED_ADDRESS'],
    ['ftp://example.com/feed', 'ERR_BLOCKED_ADDRESS'],
    ['not a url', 'ERR_INVALID_URL'],
  ];
  for (const [url, code] of cases) {
    it(`${url} rejects with ${code}`, async () => {
      await assert.rejects(parseUrl(url), (err) => {
        assert.ok(err instanceof Error);
        assert.strictEqual(err.name, 'FetchError');
        assert.strictEqual(err.code, code);
        return true;
      });
    });
  }

  it('parseUrlWithOptions rejects with the same shape', async () => {
    await assert.rejects(parseUrlWithOptions('http://127.0.0.1/'), (err) => {
      assert.strictEqual(err.name, 'FetchError');
      assert.strictEqual(err.code, 'ERR_BLOCKED_ADDRESS');
      return true;
    });
  });
});
