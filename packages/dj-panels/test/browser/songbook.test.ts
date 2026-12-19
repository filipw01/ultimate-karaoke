import assert from 'node:assert/strict';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { findChromium, openPage } from './chromium.ts';
import type { OpenPage } from './chromium.ts';

const chromium = findChromium();
const skip = chromium ? false : 'there is no Chromium: give its path in CHROMIUM';

describe('in a browser', { skip }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'songbook.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  test('the phone page has one set of addresses and a QR code', async () => {
    await page.js('test.book.start()');
    assert.deepEqual(await page.js(`[...document.querySelectorAll('#app .ukd-address')].map(p => p.textContent)`),
      ['http://192.168.1.23:8090\nhttp://10.8.0.2:8090']);
    await page.click('.ukd-code');
    assert.equal(await page.js('test.book.view.isCodeFullScreen'), true);
    await page.js('test.book.stop()');
    assert.equal(await page.js('document.querySelectorAll(".ukd-address").length'), 0);
  });
});
