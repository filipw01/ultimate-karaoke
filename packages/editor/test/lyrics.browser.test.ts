import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';

const chromium = findChromium();
/** EDITOR_PICTURES=<folder>: what it looks like, dark and light. */
const pictures = process.env['EDITOR_PICTURES'];

describe('the lines under the preview, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/side.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const show = async (song: string, panels = { preview: true, inspector: true }) => {
    await page.js(`test.show(${JSON.stringify(song)}, ${JSON.stringify(panels)})`);
    await wait(250);
  };
  const marked = () => page.js<number[]>(`[...document.querySelectorAll('.uke-lyrics button')].flatMap((b, i) => b.ariaCurrent ? [i] : [])`);
  const row = (n: number) => `.uke-lyrics li:nth-child(${n + 1}) button`;
  /** Wholly inside the list. */
  const isSeen = (n: number) => page.js<boolean>(`(() => {
    const [list, row] = ['.uke-lyrics', ${JSON.stringify(row(n))}].map(s => document.querySelector(s).getBoundingClientRect());
    return row.top >= list.top - 1 && row.bottom <= list.bottom + 1;
  })()`);
  const seeks = () => page.js<string[]>(`test.audio.calls.splice(0).filter(call => call.startsWith('seek'))`);
  const save = async (name: string) => {
    if (!pictures) return;
    mkdirSync(pictures, { recursive: true });
    for (const theme of ['dark', 'light']) {
      await page.js(`document.documentElement.dataset.theme = '${theme}'`);
      await wait(100);
      writeFileSync(join(pictures, `${name}-${theme}.png`), await page.picture());
    }
    await page.js(`document.documentElement.dataset.theme = 'dark'`);
  };

  test('a click takes the playhead to the line, marks it, and gives the keyboard back to the notes', async () => {
    await page.size(1440, 900);
    await show('song');
    await seeks();
    await page.click(row(2));
    await wait(150);
    assert.deepEqual(await seeks(), ['seek 5000']);
    assert.deepEqual(await marked(), [2]);
    assert.equal(await page.js('document.activeElement.tagName'), 'CANVAS');
  });

  test('the line that is sung stays in view, also when the song plays', async () => {
    await page.js(`test.audio.seek(61_500)`);
    await page.js(`document.querySelector(${JSON.stringify(row(30))}).click()`);
    await wait(200);
    assert.deepEqual([await marked(), await isSeen(30)], [[30], true]);
    await page.js(`document.querySelector('.uke-roll canvas').focus()`);
    await page.key(' ');
    await wait(2400);
    await page.key(' ');
    await wait(200);
    assert.deepEqual([await marked(), await isSeen(31)], [[31], true]);
    assert.match(await page.js<string>(`document.querySelector(${JSON.stringify(row(31))}).querySelector('i').textContent`), /^dola/);
    await save('lyrics');
  });

  test('with the keys: up and down through the lines, Enter goes there; no note moves', async () => {
    await page.js(`document.querySelector(${JSON.stringify(row(31))}).focus()`);
    await page.js(`document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true }))`);
    await seeks();
    await page.key('Enter');
    await wait(150);
    assert.deepEqual([await seeks(), await marked()], [['seek 65000'], [32]]);
  });

  test('a duet says whose line it is', async () => {
    await show('duet');
    const who = (n: number) => page.js<string>(`document.querySelector(${JSON.stringify(row(n))}).querySelector('.uke-whose').title`);
    assert.deepEqual([await who(0), await who(1)], ['Ann', 'Ben']);
    await page.js(`document.querySelector(${JSON.stringify(row(5))}).click()`);
    await wait(150);
    assert.deepEqual(await marked(), [4, 5], 'both sing');
    await save('lyrics-duet');
  });

  test('at 1280 × 720 there is room for the lines and the inspector; without it the lines have the rest', async () => {
    await page.size(1280, 720);
    const height = (selector: string) => page.js<number>(`document.querySelector('${selector}').clientHeight`);
    await show('song');
    assert.ok(await height('.uke-lyrics') > 100 && await height('.uke-inspector') > 150);
    await save('lyrics-small');
    await show('song', { preview: true, inspector: false });
    assert.ok(await height('.uke-lyrics') > 300);
    await page.size(1440, 900);
  });
});
