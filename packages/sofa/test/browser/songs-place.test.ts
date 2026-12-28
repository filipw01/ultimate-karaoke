import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { PAGES } from '../../src/settings-host.ts';
import { findChromium, openPage } from './chromium.ts';
import type { OpenPage } from './chromium.ts';
import { faults } from './faults.ts';

const chromium = findChromium();
/** PAGE_PICTURES=<folder>: every scene at 1920 × 1080, in both languages. */
const pictures = process.env['PAGE_PICTURES'];
/** As apps/desktop/test/browser/tv-fits.test.ts. */
const SIZES = [[1280, 720], [1920, 1080], [3840, 2160], [1920, 1010], [1420, 860], [1024, 768], [2560, 1080], [3440, 1440]] as const;

/** Song 4 has the longest names, 0 is a duet, 12 is broken. */
const SCENES: Record<string, string> = {
  'songs': '',
  'songs, searched': 'await type("a")',
  'songs, nothing found': 'await type("Przedostatni pociąg do Koluszek")',
  'songs, filter': 'press(\'[data-do="filter"]\')',
  'songs, filters on': 'for (const value of ["Duets", "Polski", "Soul", "1990", "Party", "home"]) { press(\'[data-do="filter"]\'); await wait(); press(`.ukp-filter-rows [data-value="${value}"]`); await wait(); press(\'[data-do="show"]\'); await wait(); }',
  'songs, queue': 'press(".ukp-track")',
  'songs, queue, who sings': 'press(".ukp-track"); await wait(); press(\'[data-do="who"]\')',
  'song, words': 'test.open({ id: "7" })',
  'song, long names': 'test.open({ id: "4" })',
  'song, duet, surprise': 'test.open({ id: "0", isSurprise: true })',
  'song, duet, five in one voice': 'test.setMost(8); test.open({ id: "0" }); await wait(); for (let i = 0; i < 5; i++) { document.querySelectorAll("[data-person]")[i].click(); await wait(); }',
  'song, broken, numbers': 'test.open({ id: "12" }); await wait(); press(\'[data-tab="numbers"]\')',
  'song, file': 'test.open({ id: "7" }); await wait(); press(\'[data-tab="file"]\')',
  'song, listening': 'test.open({ id: "7" }); await wait(); press(\'[data-do="chorus"]\')',
  ...Object.fromEntries(PAGES.map(name => [`settings, ${name}`, `test.showSettings("${name}")`])),
};

describe('the places Songs and Settings, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openPage(chromium!, join(import.meta.dirname, 'songs-place.tsx'));
    await page.js(`window.faults = ${faults}; window.wait = () => new Promise(done => setTimeout(done, 40));
      window.press = selector => document.querySelector(selector).click();
      window.type = async text => { const field = document.querySelector('.ukp-search input'); field.value = text; field.dispatchEvent(new InputEvent('input', { bubbles: true })); await wait(); }; 0`);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });
  const anew = async () => {
    await page.js('test.anew(); wait()');
    await page.js('wait()');
    await page.js('test.said(); 0');
  };
  const run = (code: string) => page.js(`(async () => { ${code}; await wait(); return 0; })()`);
  const said = () => page.js<string[]>('test.said()');
  const text = (selector: string) => page.js<string>(`document.querySelector(${JSON.stringify(selector)})?.textContent ?? ''`);
  const count = (selector: string) => page.js<number>(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
  const focused = () => page.js<string>('(e => e.dataset.do ?? (e.dataset.row ? `row ${e.dataset.row}` : e.className))(document.activeElement)');

  describe('nothing is cut off and nothing lies over anything', () => {
    for (const [name, code] of Object.entries(SCENES)) {
      test(name, async () => {
        const wrong: string[] = [];
        for (const language of ['en', 'pl']) {
          await page.js(`test.setLanguage('${language}'); 0`);
          await anew();
          await run(code);
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            await page.js('wait()');
            for (const fault of await page.js<string[]>('faults("#place")')) wrong.push(`${width} × ${height}, ${language}: ${fault}`);
          }
          if (pictures) {
            await page.size(1920, 1080);
            await page.js('wait()');
            writeFileSync(join(pictures, `${language}-${name.replaceAll(/[^a-z0-9]+/g, '-')}.png`), await page.picture());
          }
        }
        assert.deepEqual(wrong, []);
      });
    }
  });

  describe('what it does', () => {
    beforeEach(async () => {
      await page.size(1920, 1080);
      await page.js(`test.setLanguage('en'); 0`);
      await anew();
    });

    test('the list draws what is seen only, and goes with the keys', async () => {
      assert.ok((await count('.ukp-song')) < 30);
      await page.click('.ukp-search input');
      await page.key('ArrowDown');
      assert.equal(await focused(), 'row 0');
      await page.key('End');
      assert.equal(await focused(), 'row 419');
      await page.key('PageUp');
      await page.key('ArrowDown');
      const row = await focused();
      await page.key('Enter');
      await page.js('wait()');
      assert.equal(await count('.ukp-song-page'), 1);
      assert.equal(await page.js('test.back()'), true);
      await run('await wait(); await wait()');
      assert.equal(await focused(), row, 'back on the same song');
    });

    test('typing searches at once; back empties the search, then it is not ours', async () => {
      await page.click('.ukp-search input');
      await run('await type("cherry")');
      assert.match(await text('.ukp-song b'), /Cherry/);
      assert.ok(await count('[data-scope]') === 3);
      assert.equal(await page.js('test.back()'), true);
      await page.js('wait()');
      assert.equal(await page.js('document.querySelector(".ukp-search input").value'), '');
      assert.equal(await page.js('test.back()'), false);
    });

    test('filters work together, are seen on the page while they are on, and go with one press', async () => {
      const shown = () => page.js<number>('test.host.rowCount()');
      const on = () => page.js<string[]>(`[...document.querySelectorAll('.ukp-on [data-on]')].map(b => b.textContent.trim())`);
      const all = await shown();
      assert.deepEqual(await on(), []);
      await run(`press('[data-do="filter"]')`);
      const counts = [all];
      for (const value of ['English', '1990', 'Pop']) {
        await run(`press('.ukp-filter-rows [data-value="${value}"]')`);
        counts.push(await shown());
      }
      assert.ok(counts.every((n, i) => n > 0 && (!i || n < counts[i - 1]!)), counts.join());
      await run(`press('[data-do="show"]')`);
      assert.deepEqual(await on(), ['English', 'Pop', '1990s']);
      assert.equal(await page.js(`document.querySelector('[data-do="filter"]').ariaPressed`), 'true');
      await run('await type("e")');
      assert.deepEqual(await on(), ['English', 'Pop', '1990s'], 'also during a search');
      await run(`press('[data-on="genre"]')`);
      assert.deepEqual([await on(), await focused()], [['English', '1990s'], await page.js('document.querySelector(".ukp-on button").className')]);
      await run(`press('[data-do="clear-filters"]')`);
      assert.deepEqual([await on(), await focused(), await page.js('test.host.query().search')], [[], 'filter', 'e'], 'the typed words stay');
      await run('await type("")');
      assert.equal(await shown(), all);
      await run(`press('[data-quick="duets"]')`);
      assert.deepEqual(await on(), [], 'the choice above the list says it');
      await run('await type("e")');
      assert.deepEqual(await on(), ['Duets'], 'which a search hides');
    });

    test('a song that is not there can be made', async () => {
      await run('await type("nowhere")');
      await run(`press('[data-do="make"]')`);
      assert.deepEqual(await said(), ['make nowhere']);
    });

    test('names are chosen, a new one is written, and the song is added', async () => {
      await run('test.open({ id: "7" })');
      assert.equal(await focused(), 'add', 'the first thing to press');
      await run(`press('[data-person="Ania"]')`);
      await page.click('[data-do="someone-else"]');
      await page.js('wait()');
      await run(`document.activeElement.value = 'Zenon'`);
      await page.key('Enter');
      await page.js('wait()');
      assert.equal(await page.js(`document.querySelector('[data-person="Zenon"]').ariaPressed`), 'true');
      await page.click('[data-do="add"]');
      await page.js('wait()');
      assert.deepEqual(await said(), ['add 7 Ania+Zenon']);
      await page.click('[data-do="added"]');
      await page.js('wait()');
      assert.equal(await count('[data-entry].open'), 1, 'the list, with the song opened under Tonight');
    });

    test('in a duet a name is in one voice, and they can swap', async () => {
      await run('test.open({ id: "0" })');
      await run(`document.querySelectorAll('[data-person="Ania"]')[0].click()`);
      await run(`document.querySelectorAll('[data-person="Tomek"]')[1].click()`);
      const pressed = () => page.js<string[]>(`[...document.querySelectorAll('[data-person]')].filter(b => b.ariaPressed === 'true').map(b => b.dataset.person)`);
      assert.deepEqual(await pressed(), ['Ania', 'Tomek']);
      await run(`press('[data-do="swap"]')`);
      assert.deepEqual(await pressed(), ['Tomek', 'Ania']);
    });

    test('as many are chosen as there are microphones', async () => {
      const five = `for (const name of ['Ania', 'Tomek', 'Babcia Zosia', 'Kuba', 'Ola']) { press('[data-person="' + name + '"]'); await wait(); }`;
      const pressed = () => count('[data-person][aria-pressed="true"]');
      await run(`test.open({ id: "7" }); await wait(); ${five}`);
      assert.equal(await pressed(), 4);
      assert.equal(await page.js(`document.querySelector('[data-person="Ola"]').disabled`), true);
      await anew();
      await run(`test.setMost(5); test.open({ id: "7" }); await wait(); ${five}`);
      assert.equal(await pressed(), 5);
      await page.click('[data-do="add"]');
      await page.js('wait()');
      assert.deepEqual(await said(), ['add 7 Ania+Tomek+Babcia Zosia+Kuba+Ola']);
    });

    test('listening: from the start, from the chorus, and to a place', async () => {
      await run('test.open({ id: "7" })');
      await run(`press('[data-do="chorus"]')`);
      assert.deepEqual(await said(), ['listen 7 62']);
      await page.js(`document.querySelector('.ukp-slide').focus(); 0`);
      await page.key('ArrowRight');
      assert.deepEqual(await said(), ['seek 67']);
      await run(`press('[data-do="listen"]')`);
      assert.equal(await page.js('test.host.listening().isPlaying'), false);
      await run('test.open(undefined)');
      assert.equal(await page.js('test.host.listening()'), undefined, 'it stops with the page');
    });

    test('a broken song is asked about before it is sung', async () => {
      await run('test.open({ id: "12" })');
      await run(`press('[data-do="sing-now"]')`);
      assert.deepEqual(await said(), []);
      await run(`press('dialog [data-do="yes"]')`);
      assert.deepEqual(await said(), ['sing 12 0']);
    });

    test('tonight: moved, chosen for, removed and cleared, and the focus stays there', async () => {
      const order = () => page.js<string>(`[...document.querySelectorAll('[data-entry]')].map(e => e.dataset.entry).join()`);
      const [first, second, ...rest] = (await order()).split(',');
      await page.click('.ukp-track');
      await page.click('.ukp-entry [data-do="down"]');
      await page.js('wait()');
      assert.equal(await order(), [second, first, ...rest].join());
      assert.equal(await focused(), 'down');
      await run(`press('.ukp-entry [data-do="who"]')`);
      await run(`press('.ukp-entry [data-person="Kuba"]')`);
      assert.match(await text('.ukp-entry.open .ukp-who'), /Kuba/);
      await page.click('.ukp-entry [data-do="remove"]');
      await page.js('wait()');
      assert.equal(await order(), [second, ...rest].join());
      assert.match(await focused(), /ukp-track/);
      await run(`press('[data-do="clear-queue"]')`);
      await run(`press('dialog [data-do="yes"]')`);
      assert.equal(await order(), '');
      assert.equal(await focused(), 'new-songs');
    });
  });
});
