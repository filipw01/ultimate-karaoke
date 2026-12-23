import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';
import { faults } from '../../sofa/test/browser/faults.ts';

const chromium = findChromium();
/** PAGE_PICTURES=<folder>: every scene at 1920 × 1080, in both languages. */
const pictures = process.env['PAGE_PICTURES'];
const SIZES = [[1280, 720], [1920, 1080], [3840, 2160], [1920, 1010], [1420, 860], [1024, 768], [2560, 1080], [3440, 1440]] as const;

describe('the Workshop as a page, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openPage(chromium!, join(import.meta.dirname, 'browser/workshop.tsx'));
    await page.js(`window.faults = ${faults}; 0`);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });
  const show = async (scene: string, language = 'en', light = false) => {
    await page.js(`test.setScene('${scene}'); test.setLanguage('${language}'); test.setLight(${light}); test.setPercent(60); test.said(); 0`);
    await page.js('new Promise(done => setTimeout(done, 40))');
  };
  const of = <T>(selector: string, what: string) => page.js<T>(`(one => ${what})(document.querySelector(${JSON.stringify(selector)}))`);
  const count = (selector: string) => page.js<number>(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
  const press = async (selector: string) => {
    await page.js(`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({ block: 'center' })`);
    await page.click(selector);
    return page.js<string[]>('test.said()');
  };
  beforeEach(() => page.size(1920, 1080));

  describe('nothing is cut off and nothing lies over anything', () => {
    for (const [scene, light] of [['busy', false], ['busy', true], ['many', false], ['empty', false]] as const) {
      test(scene + (light ? ', light' : ''), async () => {
        const wrong: string[] = [];
        for (const language of ['en', 'pl']) {
          await show(scene, language, light);
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            for (const fault of await page.js<string[]>(`faults('#place')`)) wrong.push(`${width} × ${height}, ${language}: ${fault}`);
            // What stands at the right does not scroll: all of it has to fit
            if (await of<number>('.ukc-side', 'one.scrollHeight - one.clientHeight') > 1) wrong.push(`${width} × ${height}, ${language}: the right half is too high`);
          }
          await page.size(1920, 1080);
          if (pictures) writeFileSync(join(pictures, `${language}-workshop-${scene}${light ? '-light' : ''}.png`), await page.picture());
        }
        assert.deepEqual(wrong, []);
      });
    }
  });

  test('its states: what is being made, what waits by itself, what needs somebody', async () => {
    await show('busy');
    assert.equal(await count('.ukc-bar i'), 8);
    assert.equal(await count('.ukc-bar .done'), 3);
    assert.equal(await of('.ukc-bar', 'one.ariaValueNow'), '3.6');
    assert.match(await of<string>('[data-job=refused] .wait', 'one.textContent'), /by itself at 21:40/);
    assert.equal(await count('[data-jobs=attention] .bad'), 2);
    assert.equal(await count('[data-jobs=attention] .on'), 1, 'one white button in a group');
  });

  test('every button tells the app, those with only an icon have a name', async () => {
    await show('busy');
    for (const id of ['pause', 'ask-now', 'fix-all', 'fix-words', 'remove-words', 'edit-done', 'clear', 'add', 'own', 'table', 'log', 'stop', 'stop-download', 'how', 'setup']) {
      assert.deepEqual(await press(`[data-do="${id}"]`), [id]);
    }
    assert.equal(await count('.ukc-round:not([aria-label])'), 0);
  });

  test('the percent moves on without the buttons being made anew', async () => {
    await show('busy');
    await page.js(`document.querySelector('[data-do="ask-now"]').focus(); test.setPercent(80); 0`);
    await page.js('new Promise(done => setTimeout(done, 40))');
    assert.equal(await of('.ukc-bar', 'one.ariaValueNow'), '3.8');
    assert.equal(await page.js('document.activeElement.dataset.do'), 'ask-now');
  });

  test('a song that is being fixed takes the right half', async () => {
    await show('fixing');
    assert.equal(await count('.ukc-side #fix'), 1);
    assert.equal(await count('.ukc-make, .ukc-lines'), 0);
    assert.equal(await count('[data-job]'), 6, 'the list stays');
  });

  test('light: the cards only', async () => {
    await show('busy', 'en', true);
    const colour = (selector: string) => of<string>(selector, 'getComputedStyle(one).backgroundColor');
    assert.equal(await colour('.ukc-jobs'), 'rgb(246, 244, 252)');
    assert.equal(await colour('.ukc-page'), 'rgba(0, 0, 0, 0)');
  });
});
