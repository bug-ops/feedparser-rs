// Acceptance tests for #564: a JavaScript string is already decoded text.
import assert from 'node:assert';
import { describe, it } from 'node:test';
import { parse, parseWithOptions } from '../index.js';

const TITLE = 'héllo wörld';

const declaredRss = (label) =>
  `<?xml version="1.0" encoding="${label}"?><rss version="2.0"><channel><title>${TITLE}</title></channel></rss>`;

describe('string input', () => {
  for (const label of ['gbk', 'euc-kr', 'shift_jis', 'iso-8859-1', 'utf-16']) {
    it(`ignores a declared ${label} encoding`, () => {
      for (const feed of [parse(declaredRss(label)), parseWithOptions(declaredRss(label), {})]) {
        assert.strictEqual(feed.feed.title, TITLE);
        assert.strictEqual(feed.encoding, 'utf-8');
        assert.strictEqual(feed.bozo, false);
      }
    });
  }
});
