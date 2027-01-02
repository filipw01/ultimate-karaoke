import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from './chromium.ts';
import type { OpenPage } from './chromium.ts';
import { faults } from './faults.ts';

const chromium = findChromium();
/** PAGE_PICTURES=<folder>: every scene at 1920 × 1080, in both languages. */
const pictures = process.env['PAGE_PICTURES'];
/** As apps/desktop/test/browser/tv-fits.test.ts. */
const SIZES = [[1280, 720], [1920, 1080], [3840, 2160], [1920, 1010], [1420, 860], [1024, 768], [2560, 1080], [3440, 1440]] as const;

const FIVE = ['Ania', 'Tomek', 'Babcia Zosia', 'Kuba', 'Ola'];
const TWELVE = [...FIVE, 'Maksymilian z Nowego Dworu', 'Wujek Zbyszek', 'Microphone 2', 'Zoë', 'Minh', 'Jo', 'Kasia i Bartek'];
interface Scene { evenings: number[]; people: string[]; open?: boolean; chosen?: number | 'all'; ended?: number }
const SCENES: Record<string, Scene> = {
  'tonight': { evenings: [31, 11, 19, 14, 23, 9], people: FIVE, open: true },
  'a past evening': { evenings: [31, 11, 19, 14, 23, 9], people: FIVE, chosen: 5 },
  'twelve singers, thirty evenings': { evenings: Array.from({ length: 30 }, (_, i) => 8 + i), people: TWELVE, chosen: 30 },
  'one song': { evenings: [1], people: ['Ania'] },
  'over time': { evenings: [31, 11, 19, 14, 23, 9], people: FIVE, open: true, chosen: 'all' },
  'over time, twelve singers': { evenings: Array.from({ length: 30 }, () => 12), people: TWELVE, chosen: 'all' },
  'ended': { evenings: [31, 11, 19], people: FIVE, ended: 3 },
  'nothing yet': { evenings: [], people: [] },
};
const QUESTIONS = {
  en: { title: 'Remove Saturday, 19 December?', about: '18:50 – 00:35 · 23 songs', goes: 'The scores of these songs, also from the charts, the best scores, the averages and the plays. This cannot be undone.', stays: 'The songs and their ratings.', no: 'Keep', yes: 'Remove' },
  pl: { title: 'Usunąć: Maksymilian z Nowego Dworu Mazowieckiego?', goes: 'Imię zniknie z kolejki, a mikrofon będzie wolny.', stays: 'Zdobyte już punkty zostają w tym wieczorze.', no: 'Zostaw', yes: 'Usuń' },
};

describe('the places of the TV, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openPage(chromium!, join(import.meta.dirname, 'pages.tsx'));
    await page.js(`window.faults = ${faults}; 0`);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });
  const wait = () => page.js('new Promise(done => setTimeout(done, 40))');
  const show = async ({ evenings, people, open = false, chosen, ended }: Scene) => {
    await page.js(`test.ask(undefined); test.choose(${JSON.stringify(chosen)}); test.setEnded(${ended}); test.fill(${JSON.stringify(evenings)}, ${JSON.stringify(people)}, ${open}); 0`);
    await wait();
    await page.js('test.said(); 0');
  };
  const text = (selector: string) => page.js<string>(`document.querySelector(${JSON.stringify(selector)})?.textContent ?? ''`);
  const said = () => page.js<string[]>('test.said()');
  const focused = () => page.js<string>('document.activeElement.dataset.do ?? document.activeElement.dataset.evening ?? document.activeElement.className');
  const focus = (selector: string) => page.js(`document.querySelector(${JSON.stringify(selector)}).focus(); 0`);

  describe('nothing is cut off and nothing lies over anything', () => {
    const look = async (name: string, language: string, selector: string) => {
      const wrong: string[] = [];
      for (const [width, height] of SIZES) {
        await page.size(width, height);
        for (const fault of await page.js<string[]>(`faults(${JSON.stringify(selector)})`)) wrong.push(`${width} × ${height}, ${language}: ${fault}`);
      }
      if (pictures) {
        await page.size(1920, 1080);
        writeFileSync(join(pictures, `${language}-${name.replaceAll(/[^a-z0-9]+/g, '-')}.png`), await page.picture());
      }
      return wrong;
    };
    for (const [name, scene] of Object.entries(SCENES)) {
      test(name, async () => {
        const wrong: string[] = [];
        for (const language of ['en', 'pl']) {
          await page.js(`test.setLanguage('${language}'); 0`);
          await show(scene);
          wrong.push(...await look(name, language, '#place'));
        }
        assert.deepEqual(wrong, []);
      });
    }
    test('a question', async () => {
      const wrong: string[] = [];
      for (const language of ['en', 'pl'] as const) {
        await page.js(`test.setLanguage('${language}'); test.ask(${JSON.stringify(QUESTIONS[language])}); 0`);
        await wait();
        wrong.push(...await look('question', language, 'dialog'));
        await page.js('test.ask(undefined); 0');
      }
      assert.deepEqual(wrong, []);
    });
  });

  describe('what it does', () => {
    beforeEach(async () => {
      await page.size(1920, 1080);
      await page.js(`test.setLanguage('en'); 0`);
      await show({ evenings: [31, 11, 19], people: FIVE, open: true });
    });

    test('this evening is there first, with a way to end it', async () => {
      assert.match(await text('.ukp-one h2'), /^Tonight$/);
      assert.match(await text('.ukp-one header p'), /^since 18:50 · 19 songs$/);
      await page.click('[data-do="end-evening"]');
      assert.deepEqual(await said(), ['askEnd']);
      assert.equal(await page.js('document.querySelector("[data-do=remove-session]")'), null);
    });

    test('Down goes to the evening before, and shows it', async () => {
      await focus('[data-evening="3"]');
      await page.key('ArrowDown');
      assert.equal(await focused(), '2');
      await wait();
      assert.match(await text('.ukp-one h2'), /^Saturday, 12 December( 2026)?$/);
      assert.match(await text('.ukp-one header p'), /^18:50 – 23:50 · 11 songs$/);
      assert.equal(await page.js('document.querySelectorAll(".ukp-sung li").length'), 11);
      await page.click('[data-do="remove-session"]');
      assert.deepEqual(await said(), ['choose 2', 'askRemove 2']);
    });

    test('Right goes into the evening, the list of its songs scrolls, Left goes back', async () => {
      await focus('[data-evening="3"]');
      for (let i = 0; i < 3 && !(await focused()).includes('ukp-sung'); i++) await page.key('ArrowRight');
      assert.match(await focused(), /ukp-sung/);
      await page.key('ArrowDown');
      assert.ok(await page.js<number>('document.querySelector(".ukp-sung").scrollTop') > 0);
      assert.match(await focused(), /ukp-sung/);
      for (let i = 0; i < 3 && !/^\d+$|^all$/.test(await focused()); i++) await page.key('ArrowLeft');
      assert.match(await focused(), /^\d+$|^all$/);
    });

    test('a key that leads nowhere is left to the app: up from the top is the row', async () => {
      await page.js('window.left = []; document.addEventListener("keydown", event => left.push([event.key, event.defaultPrevented])); 0');
      await focus('[data-evening="all"]');
      await page.key('ArrowUp');
      assert.deepEqual(await page.js('left'), [['ArrowUp', false]]);
    });

    test('one that is removed gives its place to another', async () => {
      await page.js('test.choose(1); test.remove(1); 0');
      await wait();
      assert.match(await text('.ukp-one h2'), /^Tonight$/);
    });

    test('over time: a press takes a line away and brings it back in its colour', async () => {
      await page.click('[data-evening="all"]');
      await wait();
      const drawn = () => page.js<string[]>('[...document.querySelectorAll(".ukp-person")].map(one => one.getAttribute("aria-pressed"))');
      const color = () => page.js<string>('getComputedStyle(document.querySelector(".ukp-key")).backgroundColor');
      assert.deepEqual(await drawn(), Array(5).fill('true'));
      const before = await color();
      await page.click('.ukp-person');
      assert.deepEqual(await drawn(), ['false', ...Array(4).fill('true')]);
      assert.notEqual(await color(), before);
      await page.click('.ukp-person');
      assert.equal(await color(), before);
      assert.equal(await page.js('document.querySelectorAll(".ukp-people thead th").length'), 5);
    });

    test('at most eight lines: the ninth has to wait', async () => {
      await show({ evenings: [24], people: TWELVE, chosen: 'all' });
      const [on, off] = await page.js<number[]>('[document.querySelectorAll(".ukp-person[aria-pressed=true]").length, document.querySelectorAll(".ukp-person:disabled").length]');
      assert.deepEqual([on, off], [8, 4]);
    });

    test('an evening that has just ended is alone, and Enter closes it', async () => {
      await show({ evenings: [31, 11], people: FIVE, ended: 2 });
      assert.equal(await page.js('document.querySelector(".ukp-evenings")'), null);
      assert.match(await text('.ukp-one .ukp-label'), /That was the evening/);
      assert.equal(await focused(), 'done');
      await page.key('Enter');
      assert.deepEqual(await said(), ['done']);
    });

    test('nothing yet: a way to the songs', async () => {
      await show({ evenings: [], people: [] });
      await page.click('[data-do="songs"]');
      assert.deepEqual(await said(), ['songs']);
    });

    test('a question: the safe answer has the focus, Escape gives it, the red one needs a step', async () => {
      const ask = async () => {
        await page.js(`test.ask(${JSON.stringify(QUESTIONS.en)}); 0`);
        await wait();
      };
      await ask();
      assert.equal(await focused(), 'no');
      await page.key('Enter');
      assert.deepEqual(await said(), ['no']);
      await ask();
      await page.key('Escape');
      assert.deepEqual(await said(), ['no']);
      await ask();
      await page.key('ArrowRight');
      assert.equal(await focused(), 'yes');
      await page.key('Enter');
      assert.deepEqual(await said(), ['no', 'yes'], 'closed first, then done');
      assert.equal(await page.js('document.querySelector("dialog")'), null);
    });
  });
});
