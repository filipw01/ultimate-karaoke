import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';

const chromium = findChromium();
/** A folder for pictures to look at. */
const pictures = process.env['PICTURES'];
const MOD = process.platform === 'darwin' ? 'Meta' : 'Control';

describe('the playhead, the strip, zoom and the range, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openPage(chromium!, join(import.meta.dirname, 'browser/long.tsx'));
    await page.size(1440, 900);
    await wait(300);
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const ROLL = '.uke-roll canvas';
  const STRIP = '.uke-bar canvas';
  const named = (name: string) => `.uke-zoom button[aria-label^="${name}"]`;
  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const text = (selector: string) => page.js<string | null>(`document.querySelector(${JSON.stringify(selector)})?.textContent ?? null`);
  const beat = async () => Number((await text('.uke-status > span'))!.match(/-?\d+/)![0]);
  /** The middle of what is seen, in hundredths of the song. */
  const middle = async () => Number(await page.js(`document.querySelector('${STRIP}').getAttribute('aria-valuenow')`));
  const zoom = async () => Number(await page.js(`document.querySelector('.uke-zoom input').value`));
  const isWhole = async () => (await page.js(`document.querySelector('.uke-zoom button').getAttribute('aria-pressed')`)) === 'true';
  const box = (selector: string) => page.js<{ x: number; y: number; width: number; height: number }>(`document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect().toJSON()`);
  const drag = async (y: number, ...xs: number[]) => {
    await page.mouse('move', xs[0]!, y);
    await page.mouse('press', xs[0]!, y);
    for (const x of xs.slice(1)) await page.mouse('move', x, y);
    await wait(50);
  };
  const picture = async (name: string) => {
    if (!pictures) return;
    mkdirSync(pictures, { recursive: true });
    for (const theme of ['dark', 'light']) {
      await page.js(`document.documentElement.dataset.theme = '${theme}'`);
      await wait(100);
      writeFileSync(join(pictures, `${name}-${theme}.png`), await page.picture());
    }
    await page.js(`document.documentElement.dataset.theme = 'dark'`);
  };

  beforeEach(async () => {
    await page.js(`document.querySelector('${ROLL}').focus()`);
    await page.key('x', ['Alt']);
    await page.click(named('Detail'));
  });

  test('the playhead goes along on the ruler', async () => {
    const { x, y } = await box(ROLL);
    await drag(y + 25, x + 300, x + 420, x + 540);
    await picture('bubble');
    const there = await beat();
    await page.mouse('release', x + 540, y + 25);
    await drag(y + 25, x + 340, x + 380);
    await page.mouse('release', x + 380, y + 25);
    assert.equal(there - (await beat()), 4, '160 pixels at 40 a beat');
  });

  test('the strip, with the mouse and with the keys', async () => {
    const { x, y, width, height } = await box(STRIP);
    await page.mouse('move', x + width / 2, y + height / 2);
    await drag(y + height / 2, x + width / 2);
    await page.mouse('release', x + width / 2, y + height / 2);
    await wait(50);
    assert.equal(await middle(), 50);
    const at = await beat();
    await drag(y + height / 2, x + width / 2, x + width * 0.6, x + width * 0.75);
    await page.mouse('release', x + width * 0.75, y + height / 2);
    assert.deepEqual([await middle(), await beat()], [75, at], 'the window alone');
    await page.js(`document.querySelector('${STRIP}').focus()`);
    await page.key('Home');
    assert.ok((await middle()) <= 1);
    await page.key('End');
    assert.ok((await middle()) >= 99);
    const before = await zoom();
    await page.key('ArrowDown');
    assert.ok((await zoom()) < before);
    for (let i = 0; i < 3; i++) await page.key('PageUp');
    assert.ok((await middle()) < 99);
  });

  test('the zoom buttons, with the mouse and with the keys', async () => {
    const close = await zoom();
    await page.click(named('This line'));
    const line = await zoom();
    await picture('line');
    await page.key('Z', ['Shift']);
    assert.deepEqual([await isWhole(), await zoom(), line < close, line > 0], [true, 0, true, true]);
    await picture('whole');
    await page.key('Z', ['Shift']);
    assert.deepEqual([await isWhole(), await zoom()], [false, line]);
    await page.key('=', [MOD]);
    assert.ok((await zoom()) > line);
  });

  test('I and O, the range on the ruler and its chip', async () => {
    const { x, y } = await box(ROLL);
    const go = async (to: number) => {
      await drag(y + 25, x + to);
      await page.mouse('release', x + to, y + 25);
      await wait(30);
    };
    await page.click(named('This line'));
    await go(300);
    await page.key('i');
    await go(700);
    await page.key('o');
    assert.match((await text('.uke-range'))!, /\d:\d\d.* – \d:\d\d/);
    await picture('range');
    await page.click('.uke-range button');
    assert.equal(await page.js(`document.querySelector('.uke-range').classList.contains('on')`), true);
    await picture('loop');
    await page.click('.uke-range button:last-child');
    assert.equal(await text('.uke-range'), null);
  });

  test('a small window has room for everything', async () => {
    await page.size(1280, 720);
    await page.click(named('This line'));
    for (const selector of ['.uke-zoom', STRIP, ROLL]) {
      const { x, y, width, height } = await box(selector);
      assert.ok(x >= 0 && y >= 0 && x + width <= 1280 && y + height <= 720 && width > 100 && height > 20, `${selector}: ${[x, y, width, height]}`);
    }
    await picture('small');
    await page.size(1440, 900);
  });

  test('a frame is ready in time while the playhead, the window and its edge are dragged', async t => {
    const measure = async (what: string, y: number, from: number, to: number) => {
      await page.mouse('move', from, y);
      await page.mouse('press', from, y);
      await page.js('void test.frames.splice(0)');
      for (let i = 1; i <= 120; i++) await page.mouse('move', from + ((to - from) * i) / 120, y);
      const frames = await page.js<{ at: number; ms: number }[]>('test.frames.splice(0)');
      await page.mouse('release', to, y);
      const sorted = frames.map(frame => frame.ms).sort((a, b) => a - b);
      const between = frames.slice(1).map((frame, i) => frame.at - frames[i]!.at).sort((a, b) => a - b);
      const of = (list: number[], share: number) => list[Math.floor((list.length - 1) * share)]!;
      t.diagnostic(`${what}: ${frames.length} frames, work ${of(sorted, 0.5).toFixed(1)} ms (95 %: ${of(sorted, 0.95).toFixed(1)}), ${of(between, 0.5).toFixed(1)} ms apart (95 %: ${of(between, 0.95).toFixed(1)})`);
      assert.ok(frames.length > 20, `${what}: ${frames.length} frames`);
      assert.ok(of(sorted, 0.5) < 16, `${what}: ${of(sorted, 0.5)} ms`);
    };
    const roll = await box(ROLL);
    const strip = await box(STRIP);
    await measure('the playhead', roll.y + 25, roll.x + 200, roll.x + 1000);
    await page.key('Z', ['Shift']);
    await measure('the playhead over the whole song', roll.y + 25, roll.x + 200, roll.x + 1000);
    await measure('the edge', strip.y + strip.height / 2, strip.x + strip.width - 1, strip.x + 300);
    await measure('the window', strip.y + strip.height / 2, strip.x + 150, strip.x + strip.width * 0.8);
  });
});
