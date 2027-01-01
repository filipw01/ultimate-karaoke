import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from './chromium.ts';
import type { OpenPage } from './chromium.ts';
import { faults } from './faults.ts';

const chromium = findChromium();
const skip = chromium ? false : 'there is no Chromium: give its path in CHROMIUM';

/** MIC_PICTURES=<folder>: eight microphones, in both languages. */
const pictures = process.env['MIC_PICTURES'];

interface Box { readonly left: number; readonly right: number; readonly top: number; readonly bottom: number }

describe('in a browser', { skip }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'slider.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const inputs = () => page.js<string[]>('test.inputs()');
  const box = (selector: string) => page.js<Box>(`(() => { const { left, right, top, bottom } = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { left, right, top, bottom }; })()`);
  const text = (selector: string) => page.js<string>(`document.querySelector(${JSON.stringify(selector)}).textContent`);
  const disabled = (selector: string) => page.js<boolean[]>(`[...document.querySelectorAll(${JSON.stringify(`${selector} .uks-step`)})].map(b => b.disabled)`);
  const set = (name: string, value: number) => page.js(`test.set(${JSON.stringify(name)}, ${value})`);

  describe('the slider', () => {
    beforeEach(async () => {
      await page.js('test.open(null)');
      for (const [name, value] of [['beside', -2], ['above', -2], ['mix', 1], ['off', 100]] as const) await set(name, value);
      await inputs();
    });

    test('its value is beside it, or above it where room is tight', async () => {
      const [value, plus, minus, track] = await Promise.all(['#beside .uks-value', '#beside .uks-step:last-of-type', '#beside .uks-step', '#beside .uks-track'].map(box));
      assert.ok(value!.left >= plus!.right, 'beside: right of the +');
      assert.ok(Math.abs((value!.top + value!.bottom) / 2 - (plus!.top + plus!.bottom) / 2) < 4, 'beside: on one line with the +');
      assert.ok(minus!.right <= track!.left && track!.right <= plus!.left, '− at the start, + at the end');
      const [above, upPlus, upMinus, upTrack] = await Promise.all(['#above .uks-value', '#above .uks-step:last-of-type', '#above .uks-step', '#above .uks-track'].map(box));
      assert.ok(above!.bottom <= upTrack!.top && above!.bottom <= upPlus!.top, 'above: over the track');
      const middle = (one: Box) => (one.left + one.right) / 2;
      assert.ok(Math.abs(middle(above!) - (upMinus!.left + upPlus!.right) / 2) < 2, 'above: in the middle');
      assert.equal(await text('#beside .uks-value'), '−2.0 dB');
    });

    test('− and + take single steps', async () => {
      await page.click('#beside .uks-step:last-of-type');
      await page.click('#beside .uks-step:last-of-type');
      await page.click('#beside .uks-step');
      assert.deepEqual(await inputs(), ['beside -1.5', 'beside -1', 'beside -1.5']);
      assert.equal(await text('#beside .uks-value'), '−1.5 dB');
      assert.deepEqual(await page.js('[...document.querySelectorAll("#beside .uks-step")].map(b => b.getAttribute("aria-label"))'), ['Gain: less', 'Gain: more']);
      assert.equal(await page.js('document.activeElement.tagName'), 'BODY', 'they keep no focus');
    });

    test('at its limits − or + is off, and nothing goes past them', async () => {
      await set('beside', 20);
      assert.deepEqual(await disabled('#beside'), [false, true]);
      await page.click('#beside .uks-step:last-of-type');
      await set('beside', -40);
      assert.deepEqual(await disabled('#beside'), [true, false]);
      await page.click('#beside .uks-step');
      await page.click('#beside .uks-knob');
      for (const key of ['ArrowLeft', 'ArrowDown', 'PageDown', 'Home']) await page.key(key);
      assert.deepEqual(await inputs(), []);
    });

    test('keys: arrows a step, Page Up and Down ten, Home and End the ends', async () => {
      await page.click('#beside .uks-knob');
      for (const key of ['ArrowRight', 'ArrowUp', 'ArrowLeft', 'PageUp', 'PageDown', 'PageDown', 'End', 'Home']) await page.key(key);
      assert.deepEqual(await inputs(), ['beside -1.5', 'beside -1', 'beside -1.5', 'beside 3.5', 'beside -1.5', 'beside -6.5', 'beside 20', 'beside -40']);
      assert.equal(await page.js('document.activeElement.getAttribute("aria-valuetext")'), '−40.0 dB');
    });

    test('MIX steps by a per cent up to 100 %, then by half a dB', async () => {
      await page.click('#mix .uks-step:last-of-type');
      await page.click('#mix .uks-step');
      await page.click('#mix .uks-step');
      assert.equal(await text('#mix .uks-value'), '99 %');
      assert.deepEqual((await inputs()).map(line => Number(Number(line.split(' ')[1]).toFixed(4))), [1.0593, 1, 0.99]);
    });

    test('the knob follows the pointer from where it was taken; a double click puts it back', async () => {
      const track = await box('#beside .uks-track');
      await page.drag('#beside .uks-knob', (track.right - track.left) / 6);
      const value = Number((await page.js<number>('test.value("beside")')).toFixed(1));
      assert.ok(Math.abs(value - 8) <= 0.5, `a sixth of the track is 10 dB: ${value}`);
      await set('beside', 5);
      await inputs();
      await page.js('document.querySelector("#beside .uks-knob").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))');
      assert.deepEqual(await inputs(), ['beside -2']);
    });

    test('a disabled one answers nothing', async () => {
      assert.deepEqual(await disabled('#off'), [true, true]);
      await page.drag('#off .uks-knob', 80);
      await page.js('document.querySelector("#off .uks-knob").focus()');
      await page.key('ArrowRight');
      assert.deepEqual(await inputs(), []);
      assert.equal(await page.js('document.querySelector("#off .uks-knob").tabIndex'), -1);
    });
  });

  describe('the place', () => {
    beforeEach(async () => {
      await page.js('test.open("microphones")');
      await page.js('new Promise(done => setTimeout(done, 50))');
      await page.js('test.calls()');
    });

    test('the pages on the left', async () => {
      const pages = await page.js<string[]>('[...document.querySelectorAll(".uks-settings nav button")].map(b => b.textContent)');
      assert.deepEqual(pages, ['Microphones', 'Sound and timing', 'Game', 'Video and effects', 'Songs and folders', 'YouTube and USDB', 'Phones', 'Making songs', 'Language', 'Shortcuts', 'Log and problems']);
      await page.click('.uks-settings nav button:nth-of-type(2)');
      assert.equal(await text('.uks-head h3'), 'Sound and timing');
      await page.click('.uks-settings nav button:nth-of-type(3)');
      assert.equal(await text('.uks-head h3'), 'Game');
      // Opened from elsewhere (a key, a link in a pane): the ring follows to the page that is shown
      await page.js('document.querySelectorAll(".uks-settings nav button")[3].click()');
      await page.js('new Promise(done => setTimeout(done, 20))');
      assert.equal(await page.js('document.activeElement.textContent'), 'Video and effects');
      await page.click('.uks-settings nav button:nth-of-type(1)');
      assert.equal(await text('.uks-head h3'), 'Microphones');
    });

    test('a slider in the table tells the core', async () => {
      await page.click('.uks-mics .uks-row:nth-child(2) [role="cell"]:nth-child(3) .uks-step:last-of-type');
      await page.js('new Promise(done => setTimeout(done, 20))');
      assert.deepEqual((await page.js<string[]>('test.calls()')).filter(call => !call.startsWith('testMics')), ['setInputGain 1 6.5']);
    });
  });
  async function visit(name: string) {
    await page.js('test.open(null)');
    await page.js('test.open("' + name + '")');
    await page.js('document.querySelector(".uks-pane").scrollTop = 0');
  }
  test('letters typed in the list of song languages jump to a name, and Enter chooses it', async () => {
    await visit('making');
    await page.click('.uks-pane .dropdown > button');
    await page.type('norw');
    assert.equal((await page.js<string>('document.activeElement.textContent')).trim(), 'Norwegian');
    await page.key('Enter');
    assert.equal(await page.js('test.room.making.view.language'), 'no');
  });
  test('Game changes the hiding step and the notes switch', async () => {
    await visit('game');
    await page.click('.uks-pane .uks-step:last-of-type');
    await page.click('.uks-pane [role=switch]');
    assert.equal(await page.js('test.room.game.view.lyricsHiding'), 'LastWord');
    assert.equal(await page.js('test.room.game.view.hideNotes'), true);
  });
  test('Phones locks the port until stopped', async () => {
    await visit('phones');
    const isLocked = () => page.js('document.querySelector(".uks-port").disabled');
    assert.equal(await isLocked(), true);
    await page.click('.uks-pane [role=switch]');
    assert.equal(await isLocked(), false);
    const type = async (text: string) => {
      await page.click('.uks-port');
      await page.js(`document.querySelector('.uks-port').select(); document.execCommand('insertText', false, '${text}')`);
      await page.key('Enter');
      return page.js('[test.room.phones.view.status.port, document.querySelector(".uks-port").value]');
    };
    assert.deepEqual(await type('8081'), [8081, '8081']);
    assert.deepEqual(await type('80'), [8081, '8081'], 'a system port is not taken');
  });
  test('Video switches the light theme', async () => {
    await visit('video');
    await page.click('.uks-setting:last-child [role=switch]');
    assert.equal(await page.js('test.room.video.view.lightTheme'), true);
  });
  test('Songs disables rescan for disabled folders', async () => {
    await visit('songs');
    await page.click('.uks-pane [role=switch]');
    assert.equal(await page.js('document.querySelector(".uks-actions button:nth-child(3)").disabled'), true);
  });
  test('Making songs steps between supported heights and toggles hidden tools', async () => {
    await visit('making');
    await page.click('.uks-pane .uks-step:last-of-type');
    assert.equal(await page.js('test.room.making.view.videoHeight'), 1080);
    await page.click('.uks-head [role=radio]:last-child');
    await page.click('.uks-columns [role=switch]');
    assert.equal(await page.js('test.room.making.view.hidden.includes("mic")'), true);
  });
  test('Online copies the login and switches text mode', async () => {
    await visit('online');
    await page.click('.uks-pane section:last-child button:last-child');
    assert.equal(await page.js('test.room.online.view.accounts.engine'), 'ania');
    await page.click('.uks-pane [role=radio]:last-child');
    assert.equal(await page.js('test.room.online.view.mode'), 'All');
  });
  test('Language chooses Polish and disables tips', async () => {
    await visit('language');
    await page.click('.uks-pane [role=radio]:last-child');
    await page.click('.uks-pane [role=switch]');
    assert.deepEqual(await page.js('test.room.language.view'), { language: 'pl', tooltips: false });
    assert.equal(await text('.uks-head h3'), 'Język');
    await page.click('.uks-pane [role=radio]');

  });
  test('Shortcuts lists the current bindings read-only', async () => {
    await visit('shortcuts');
    assert.equal(await page.js('document.querySelectorAll(".uks-shortcuts kbd").length'), 22);
    assert.equal(await text('.uks-shortcuts kbd'), 'Tab');
    for (const language of ['pl', 'en']) {
      await page.js(`test.room.language.host.chooseLanguage("${language}")`);
      await visit('shortcuts');
      assert.deepEqual(await page.js(`[...document.querySelectorAll('.uks-shortcuts kbd')].filter(key => ['M', 'N'].includes(key.textContent)).length`), 0);
    }
  });
  test('the arrows go from the list of pages into the page, and scroll one with nothing to press', async () => {
    await visit('shortcuts');
    const where = await page.js<string>(`(() => {
      Object.assign(document.querySelector('.demo-place').style, { width: '1165px', height: '538px', fontSize: '19.2px' });
      const arrow = key => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
      document.querySelector('.uks-settings nav [aria-current]').focus();
      arrow('ArrowRight');
      const pane = document.querySelector('.uks-pane');
      const isThere = document.activeElement === pane;
      arrow('ArrowDown');
      return isThere + ' ' + (pane.scrollTop > 0);
    })()`);
    assert.equal(where, 'true true');
  });
  test('Log offers restart after restoring', async () => {
    await visit('log');
    await page.click('.uks-pane section:nth-of-type(2) button:last-child');
    assert.equal(await page.js('test.room.log.view.restartNeeded'), true);
    assert.match(await text('.uks-pane'), /Quit now/);
  });
  test('each localized pane fits the width of the TV at both sizes, and what is longer scrolls to its end', async () => {
    const wrong: string[] = [];
    for (const language of ['en', 'pl']) {
      await page.js(`test.room.language.host.chooseLanguage("${language}")`);
      for (const name of ['microphones','sound','game','video','songs','phones','making','online','language','shortcuts','log']) {
        await visit(name);
        for (const width of [1280,1920]) {
          const overflow = await page.js(`(() => {
            const pane = document.querySelector('.uks-pane');
            // The place between the row and the foot (apps/desktop, shell.css)
            Object.assign(document.querySelector('.demo-place').style, { width: '${width * 0.91}px', height: '${width * (9 / 16 - 9.5 * 0.015)}px', fontSize: '${width * 0.015}px' });
            const nav = document.querySelector('.uks-settings nav');
            const wrong = [pane, nav].filter(e => e.scrollWidth > e.clientWidth).map(e => e.localName + ' ' + (e.scrollWidth - e.clientWidth) + ' px too wide');
            if (nav.scrollHeight > nav.clientHeight) wrong.push('the list of pages is too long');
            // The two that are looked at while something is turned stay whole
            if (pane.matches('.dense') && pane.scrollHeight > pane.clientHeight) wrong.push(pane.scrollHeight - pane.clientHeight + ' px too long');
            pane.scrollTop = pane.scrollHeight;
            const end = Math.max(...[...pane.children].map(e => e.getBoundingClientRect().bottom));
            if (end > pane.getBoundingClientRect().bottom + 1) wrong.push('its end cannot be reached');
            pane.scrollTop = 0;
            return wrong.join();
          })()`);
          if (overflow) wrong.push(`${name} ${language} ${width}: ${overflow}`);
          const overlaps = await page.js<string[]>(`(() => {
            const marks = [...document.querySelectorAll('.uks-pane .uks-marks')].map(m => [...m.children].map(s => s.getBoundingClientRect()));
            return marks.flatMap(boxes => boxes.slice(1).flatMap((box, i) => box.left < boxes[i].right - 0.5 && box.top < boxes[i].bottom - 0.5 ? [i] : []))
              .map(String);
          })()`);
          assert.deepEqual(overlaps, [], 'marks under a slider overlap: ' + name + ' ' + language + ' ' + width);
        }
      }
    }
    assert.deepEqual(wrong, []);
  });

  describe('more than four microphones', () => {
    const wait = () => page.js('new Promise(done => setTimeout(done, 40))');
    const sized = (width: number) => page.js(`Object.assign(document.querySelector('.demo-place').style, { width: '${width * 0.91}px', height: '${width * (9 / 16 - 9.5 * 0.015)}px', fontSize: '${width * 0.015}px' }); 0`);
    const buttons = () => page.js<string[]>('[...document.querySelectorAll(".uks-pane button")].map(one => one.textContent)');
    const press = async (name: string) => {
      await page.js(`[...document.querySelectorAll(".uks-pane button")].find(one => one.textContent === ${JSON.stringify(name)}).click()`);
      await wait();
    };
    const plug = async (id: number, side: string) => {
      await page.js(`test.core.setMic(${id}, { deviceId: test.core.micsView.devices[0].deviceId, side: "${side}" })`);
      await wait();
    };
    before(async () => {
      await page.js('test.room.language.host.chooseLanguage("en")');
      await visit('microphones');
      for (const id of [1, 2, 3, 4]) await plug(id, 'Left');
    });

    test('the way to a fifth is among what is for all of them, and makes the page no longer', async () => {
      for (const language of ['en', 'pl']) {
        await page.js(`test.room.language.host.chooseLanguage("${language}")`);
        await page.size(1920, 1080);
        await sized(1920);
        await wait();
        if (pictures) {
          mkdirSync(pictures, { recursive: true });
          writeFileSync(join(pictures, `${language}-settings-4.png`), await page.picture());
        }
        assert.deepEqual(await page.js(`(${faults})('.uks-pane')`), []);
        const [withIt, without] = await page.js<number[]>(`(() => {
          const pane = document.querySelector('.uks-pane'), row = pane.querySelector('.wide > .uks-line:last-child');
          const height = pane.scrollHeight;
          row.style.display = 'none';
          const less = pane.scrollHeight;
          row.style.display = '';
          return [height, less];
        })()`);
        assert.equal(withIt, without, language);
      }
      await page.js('test.room.language.host.chooseLanguage("en")');
    });

    test('one is added at a time, once all have a device, and there are at most eight', async () => {
      for (const id of [5, 6, 7, 8]) {
        await press('Add a microphone');
        assert.equal(await page.js('document.querySelectorAll(".uks-mics .uks-row:not(.head)").length'), id);
        assert.equal(await text('.uks-row.sel b'), `Microphone ${id}`, 'the new one is chosen');
        assert.ok(!(await buttons()).includes('Add a microphone'), 'not before it has a device');
        await plug(id, 'Left');
      }
      assert.ok(!(await buttons()).includes('Add a microphone'), 'eight is all');
    });

    test('all are calibrated in one go, and the button counts', async () => {
      await page.js('test.hold()');
      await press('Calibrate all');
      const of = await page.js<number>('test.core.micsView.mics.filter(one => one.connected).length');
      const shown = await buttons();
      await page.js('test.letGo()');
      assert.ok(shown.includes(`Calibrating 1 of ${of}`), shown.join());
      await wait();
      assert.ok((await buttons()).includes('Calibrate all'));
    });

    test('eight fit the width in both languages, nothing lies over anything, and the end is reached', async () => {
      const wrong: string[] = [];
      await page.js('test.core.setMicName(7, "Maksymilian z Nowego Dwo"); 0');
      if (pictures) mkdirSync(pictures, { recursive: true });
      for (const language of ['en', 'pl']) {
        await page.js(`test.room.language.host.chooseLanguage("${language}")`);
        for (const [width, height] of [[1280, 720], [1920, 1080], [3840, 2160]] as const) {
          await page.size(width, height);
          await sized(width);
          for (const end of [false, true]) {
            await page.js(`(() => { const pane = document.querySelector('.uks-pane'); pane.scrollTop = ${end} ? pane.scrollHeight : 0; })()`);
            await wait();
            for (const fault of await page.js<string[]>(`(${faults})('.uks-pane')`)) wrong.push(`${width}, ${language}: ${fault}`);
            if (pictures && width === 1920) writeFileSync(join(pictures, `${language}-settings-8${end ? '-end' : ''}.png`), await page.picture());
          }
          if (await page.js(`(() => { const pane = document.querySelector('.uks-pane'); return Math.max(...[...pane.children].map(one => one.getBoundingClientRect().bottom)) > pane.getBoundingClientRect().bottom + 1; })()`)) wrong.push(`${width}, ${language}: its end cannot be reached`);
        }
      }
      assert.deepEqual(wrong, []);
    });

    test('one that was added is forgotten and goes', async () => {
      await page.js('test.room.language.host.chooseLanguage("en")');
      await page.js('test.core.forget(8)');
      await wait();
      assert.equal(await page.js('document.querySelectorAll(".uks-mics .uks-row:not(.head)").length'), 7);
      assert.ok((await buttons()).includes('Add a microphone'));
    });
  });
});
