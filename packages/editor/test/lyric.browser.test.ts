import assert from 'node:assert/strict';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';

const chromium = findChromium();

describe('writing on the notes, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/editor.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  /** The field's text, null without one; it has to have the keyboard, with all of it selected. */
  const field = () => page.js<string | null>(`(() => {
    const field = document.querySelector('.uke-lyric');
    if (!field) return null;
    const all = field.selectionStart === 0 && field.selectionEnd === field.value.length;
    return (document.activeElement === field && all ? '' : 'not ready: ') + field.value;
  })()`);
  const onCanvas = () => page.js<boolean>(`document.activeElement === document.querySelector('.uke-roll > canvas')`);
  const syllable = () => page.js<string>(`document.querySelector('.uke-inspector [aria-label=Syllable]').value`);
  const undo = () => page.click('[aria-label="Undo"]');

  beforeEach(async () => {
    await page.js('test.show(false)');
    await wait(200);
    await page.key('y');
  });

  test('Tab, Enter and Escape in the field on the note', async () => {
    await page.key('Enter');
    assert.equal(await field(), 'Hel');
    await page.type('Hal');
    await page.key('Tab');
    assert.equal(await field(), 'lo');
    await page.type('li');
    await page.key('Enter');
    assert.deepEqual([await field(), await onCanvas(), await syllable()], [null, true, 'li']);
    await page.key('Enter');
    await page.type('never');
    await page.key('Escape');
    assert.deepEqual([await field(), await onCanvas(), await syllable()], [null, true, 'li']);
    await undo();
    assert.equal(await syllable(), 'lo', 'each syllable is a step of its own');
  });

  test('a double click opens it where the note is; a press on a button keeps what was typed', async () => {
    await page.key('Enter');
    const place = await page.js<number[]>(`(({ left, top, height }) => [left + 12, top + height / 2])(document.querySelector('.uke-lyric').getBoundingClientRect())`);
    await page.key('Escape');
    await page.js(`document.querySelector('.uke-roll > canvas').dispatchEvent(new MouseEvent('dblclick', { clientX: ${place[0]}, clientY: ${place[1]} }))`);
    await wait(50);
    assert.equal(await field(), 'Hel');
    await page.type('Ho');
    await page.click('.uke-edit-tools button:nth-child(2)');
    assert.deepEqual([await field(), await syllable()], [null, 'Ho']);
    assert.equal(await page.js(`document.querySelector('.uke-edit-tools button:nth-child(2)').getAttribute('aria-pressed')`), 'true');
    assert.match(await page.js<string>(`document.querySelector('.uke-mode').textContent`), /^Blade/);
    await page.key('Escape');
    assert.equal(await page.js(`document.querySelector('.uke-mode')`), null);
  });
});
