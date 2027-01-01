import assert from 'node:assert/strict';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';

const chromium = findChromium();

describe('the preview of a YouTube video, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/editor.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const named = (name: string) => `[aria-label^="${name}"]`;
  const count = (selector: string) => page.js<number>(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
  const calls = () => page.js<string[]>('test.video.calls.splice(0)');
  const text = (selector: string) => page.js<string | undefined>(`document.querySelector(${JSON.stringify(selector)})?.textContent`);
  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const open = async (withPreview = true) => {
    await page.js(`test.show(${withPreview})`);
    await wait(200);
    await page.click('.uke-top ' + named('More'));
    await page.click('.uke-menu ' + named('Song files'));
    await wait(100);
    if (!(await count('input[placeholder^="Empty"]'))) await page.click('.uke-dialog .toggle');
    await page.click('.uke-dialog form button');
    await wait(50);
  };
  const VIDEO = '.uke-entry:nth-child(2) ';
  beforeEach(async () => {
    await open();
    await calls();
  });

  test('an app that cannot play one offers none', async () => {
    assert.equal(await count('.uke-dialog ' + named('Preview')), 4, 'three found, and the address');
    await open(false);
    assert.equal(await count('.uke-dialog ' + named('Preview')), 0);
  });

  test('loading, playing, paused, ended, closed', async () => {
    const isOpen = () => page.js<boolean>(`getComputedStyle(document.querySelector('.uke-video')).backgroundColor === 'rgba(0, 0, 0, 0)'`);
    await page.click(VIDEO + named('Preview'));
    assert.deepEqual(await calls(), ['start made-up-id2']);
    assert.equal(await text('.uke-video'), 'Loading the preview…');
    assert.equal(await isOpen(), false);

    await page.js('test.video.loaded(183)');
    assert.equal(await isOpen(), true, 'the picture below is seen');
    await page.js('test.pass(65)');
    await wait(150);
    assert.deepEqual([await text('.uke-controls .uke-time'), await text('.uke-controls input + .uke-time')], ['1:05', '3:03']);
    await page.click('.uke-controls ' + named('Pause'));
    assert.equal(await isOpen(), true);
    await page.js('test.video.end()');
    assert.equal(await isOpen(), false, 'the app has closed the page again');
    await page.click('.uke-controls ' + named('Play'));
    assert.equal(await isOpen(), true);
    assert.deepEqual(await calls(), ['toggle', 'toggle']);

    await page.click('.uke-controls ' + named('Close the preview'));
    assert.deepEqual([await calls(), await count('.uke-video')], [['stop made-up-id2'], 0]);
  });

  test('where the app has no video layer, the box stays black', async () => {
    await page.click(VIDEO + named('Preview'));
    await page.js(`test.video.loaded(); document.documentElement.toggleAttribute('data-sees-no-video', true)`);
    assert.equal(await page.js(`getComputedStyle(document.querySelector('.uke-video')).backgroundColor`), 'rgb(0, 0, 0)');
    await page.js(`document.documentElement.toggleAttribute('data-sees-no-video', false)`);
  });

  test('the cover and the background are equally high', async () => {
    const [cover, background] = await page.js<number[]>(`[...document.querySelectorAll('.uke-pictures .uke-picture')].map(one => one.getBoundingClientRect().height)`);
    assert.ok(cover! > 100 && Math.abs(cover! - background!) < 1, `${cover} and ${background}`);
  });

  test('a jump comes once, when the knob is let go', async () => {
    await page.click(VIDEO + named('Preview'));
    await page.js('test.video.loaded(100)');
    await calls();
    await page.drag('.uke-controls input', 40);
    const sent = await calls();
    assert.equal(sent.length, 1, sent.join());
    assert.match(sent[0]!, /^seek (5|6|7)\d$/);
  });

  test('another one, the same one again, the one that is used, and the window that closes end it', async () => {
    const isOver = async (end: () => Promise<void>, then: string[] = []) => {
      await page.click(VIDEO + named('Preview'));
      await page.js('test.video.loaded()');
      await calls();
      await end();
      assert.deepEqual(await calls(), ['stop made-up-id2', ...then]);
    };
    await isOver(() => page.click('.uke-entry:nth-child(3) ' + named('Preview')), ['start made-up-id3']);
    await page.click('.uke-entry:nth-child(3) ' + named('Close'));
    await calls();
    await isOver(() => page.click(VIDEO + named('Close the preview')));
    await isOver(() => page.click(VIDEO + '.button.plain'));
    assert.equal(await page.js(`document.querySelector('input[placeholder^="Empty"]').value`), 'https://www.youtube.com/watch?v=made-up-id2');
    // The address can be looked at, too
    await page.click('.uke-form > .uke-inline ' + named('Preview'));
    assert.deepEqual(await calls(), ['start made-up-id2']);
    await page.key('Escape');
    assert.deepEqual([await calls(), await count('dialog')], [['stop made-up-id2'], 0]);
  });

  test('what went wrong, and once more', async () => {
    await page.click(VIDEO + named('Preview'));
    await page.js(`test.video.fail('This video is private')`);
    assert.equal(await text('.uke-video p'), 'This video is private');
    await calls();
    await page.click('.uke-video button');
    assert.deepEqual([await calls(), await text('.uke-video')], [['stop made-up-id2', 'start made-up-id2'], 'Loading the preview…']);
  });

  test('the picture is as wide as the window, under its title, and what scrolls does not move it', async () => {
    await page.click(VIDEO + named('Preview'));
    const place = () => page.js<number[]>(`(() => {
      const [box, dialog, head] = ['.uke-video', 'dialog', 'dialog .head'].map(one => document.querySelector(one).getBoundingClientRect());
      return [box.left - dialog.left, dialog.right - box.right, box.top - head.bottom, Math.round(box.width / box.height * 100)].map(Math.round);
    })()`);
    assert.deepEqual(await place(), [1, 1, 0, 178]);
    await page.js(`document.querySelector('.uke-dialog-body').scrollTop = 200`);
    assert.deepEqual(await place(), [1, 1, 0, 178]);
  });

  test('the song stops when a video starts', async () => {
    await page.key('Escape');
    await page.key(' ');
    await wait(200);
    assert.equal(await count('.uke-toolbar ' + named('Pause')), 1);
    await page.click('.uke-top ' + named('More'));
    await page.click('.uke-menu ' + named('Song files'));
    await wait(100);
    await page.click('.uke-dialog form button');
    await page.click(VIDEO + named('Preview'));
    await wait(100);
    assert.equal(await count('.uke-toolbar ' + named('Pause')), 0);
  });
});
