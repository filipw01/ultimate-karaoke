import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';
import pl from '../languages/pl.json' with { type: 'json' };

const chromium = findChromium();
/** With it the pictures are kept there. */
const pictures = process.env['EDITOR_PICTURES'];

describe('the inspector as a form, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/editor.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const open = async (options: object = {}) => {
    await page.js(`test.open(${JSON.stringify({ panels: { preview: false, inspector: true }, ...options })})`);
    await wait(250);
  };
  const named = (name: string) => `.uke-inspector [aria-label=${JSON.stringify(name)}]`;
  const value = (name: string) => page.js<string>(`document.querySelector(${JSON.stringify(named(name))}).value`);
  const values = (...names: string[]) => Promise.all(names.map(value));
  const pressed = () => page.js<string[]>(`[...document.querySelectorAll('.uke-inspector [aria-pressed=true]')].map(one => one.textContent)`);
  const onCanvas = () => page.js<boolean>(`document.activeElement === document.querySelector('.uke-roll > canvas')`);
  const fill = async (name: string, text: string, key: string | null = 'Enter') => {
    await page.js(`document.querySelector(${JSON.stringify(named(name))}).select()`);
    await page.type(text);
    if (key) await page.key(key);
    await wait(50);
  };
  const shot = async (name: string) => {
    if (!pictures) return;
    mkdirSync(pictures, { recursive: true });
    writeFileSync(join(pictures, `${name}.png`), await page.picture());
  };
  const undo = () => page.click('[aria-label="Undo"]');
  /** The first note. */
  const first = () => page.key('y');
  const all = () => page.key('a', ['Control']);

  test('each value of a note is typed; each is an undo step', async () => {
    await open();
    await first();
    assert.deepEqual(await values('Syllable', 'Pitch', 'Starts at beat', 'Length'), ['Lan', 'C4', '0', '5']);
    assert.deepEqual(await pressed(), ['No', 'Normal']);
    await shot('inspector-note');
    await fill('Syllable', 'Len');
    assert.equal(await onCanvas(), true);
    await fill('Pitch', 'd#4');
    await fill('Starts at beat', '-2');
    await fill('Length', '6');
    await page.click(`${named('End of a word')} button`);
    await page.click(`${named('Kind of note')} button:nth-child(2)`);
    assert.deepEqual([await values('Syllable', 'Pitch', 'Starts at beat', 'Length'), await pressed()], [['Len', 'D#4', '-2', '6'], ['Yes', 'Golden']]);
    for (let i = 0; i < 5; i++) await undo();
    assert.deepEqual([await values('Syllable', 'Pitch', 'Starts at beat', 'Length'), await pressed()], [['Len', 'C4', '0', '5'], ['No', 'Normal']]);
  });

  test('buttons and arrow keys step; what makes no sense and Escape leave it as it was', async () => {
    await open();
    await first();
    await page.click(named('Pitch +1'));
    assert.equal(await value('Pitch'), 'C#4');
    await fill('Length', '7', 'ArrowUp');
    assert.equal(await value('Length'), '8', 'what was typed, and one more');
    await fill('Length', '3', 'Escape');
    await fill('Starts at beat', 'x');
    await fill('Pitch', 'Q4');
    assert.deepEqual(await values('Pitch', 'Starts at beat', 'Length'), ['C#4', '0', '8']);
    assert.match(await page.js<string>(`document.querySelector('.uke-toast, .toast').textContent`), /C4 or F#3/);
  });

  test('what was typed stays with its note when another one is pressed', async () => {
    await page.size(1200, 900);
    await open();
    await first();
    const left = await page.js<number>(`document.querySelector('.uke-heads').getBoundingClientRect().right`);
    const pressNote = async (fromNames: number, y: number) => {
      const x = left + fromNames;
      await page.mouse('press', x, y);
      await page.mouse('release', x, y);
      await wait(50);
    };
    await fill('Syllable', 'Len', null);
    await pressNote(250, 413);
    assert.equal(await value('Syllable'), 'terns');
    await pressNote(130, 525);
    assert.equal(await value('Syllable'), 'Len');
  });

  test('several notes: all change together, and where they differ it says so', async () => {
    await open();
    await first();
    await fill('Length', '4');
    await all();
    assert.equal(await page.js(`document.querySelector('.uke-inspector h3').textContent`), 'Selected notes: 30');
    assert.deepEqual([await value('Length'), await page.js(`document.querySelector(${JSON.stringify(named('Length'))}).placeholder`)], ['', 'Mixed']);
    await shot('inspector-many');
    await page.click(named('Length +1'));
    assert.equal(await value('Length'), '', 'each is one longer');
    await fill('Length', '3');
    assert.equal(await value('Length'), '3');
    await page.click(named('Pitch +12'));
    await page.click(named('Move, beats +4'));
    await page.click(`${named('Kind of note')} button:nth-child(3)`);
    assert.deepEqual(await pressed(), ['Rap']);
    await page.key('Escape');
    await first();
    assert.deepEqual([await values('Pitch', 'Starts at beat', 'Length'), await pressed()], [['C5', '4', '3'], ['No', 'Rap']]);
  });

  test('title, artist and language', async () => {
    await open();
    await page.click('.uke-tabs button:nth-child(2)');
    await fill('Title', ' New Song ');
    await fill('Artist', '');
    await page.js(`(() => { const s = document.querySelector(${JSON.stringify(named('Language'))}); s.value = 'de'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await wait(50);
    assert.deepEqual(await values('Title', 'Artist', 'Language'), ['New Song', 'The Nobodies', 'de']);
    assert.match(await page.js<string>(`document.querySelector('.uke-song').textContent`), /^New Song The Nobodies/);
    await shot('inspector-song');
  });

  test('nothing is cut off, in both languages and narrow', async () => {
    await page.js(`globalThis.english = { ...TEXTS }; 0`);
    for (const [language, texts] of [['en', {}], ['pl', pl]] as const) {
      await page.js(`Object.assign(TEXTS, ${JSON.stringify(texts)}); 0`);
      await open({ panels: { preview: true, inspector: true } });
      for (const [width, height] of [[1440, 900], [1024, 768]] as const) {
        await page.size(width, height);
        for (const state of ['one', 'many', 'song']) {
          await page.click(`.uke-tabs button:nth-child(${state === 'song' ? 2 : 1})`);
          await page.js(`document.querySelector('.uke-roll > canvas').focus()`);
          if (state === 'one') await first();
          if (state === 'many') await all();
          await wait(50);
          const cut = await page.js<string[]>(`(() => { const side = document.querySelector('.uke-inspector'); const right = side.getBoundingClientRect().left + side.clientWidth; return [...side.querySelectorAll('.uke-form-rows *')].filter(one => one.tagName !== 'OPTION' && (one.getBoundingClientRect().right > right || one.tagName === 'BUTTON' && (one.scrollWidth > one.clientWidth + 1 || one.scrollHeight > one.clientHeight + 1))).map(one => one.outerHTML); })()`);
          assert.deepEqual(cut, [], `${language} ${state} ${width}`);
          await shot(`inspector-${language}-${state}-${width}`);
        }
      }
    }
    await page.js('Object.assign(TEXTS, english); 0');
  });
});
