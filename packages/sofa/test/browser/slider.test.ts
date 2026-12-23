import assert from 'node:assert/strict';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from './chromium.ts';
import type { OpenPage } from './chromium.ts';

const chromium = findChromium();
const skip = chromium ? false : 'there is no Chromium: give its path in CHROMIUM';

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
  test('Game changes the hiding step and the notes switch', async () => {
    await visit('game');
    await page.click('.uks-pane .uks-step:last-of-type');
    await page.click('.uks-pane [role=switch]');
    assert.equal(await page.js('test.room.game.view.lyricsHiding'), 'LastWord');
    assert.equal(await page.js('test.room.game.view.hideNotes'), true);
  });
  test('Phones locks the port until stopped', async () => {
    await visit('phones');
    assert.deepEqual(await disabled('.uks-pane'), [true,true]);
    await page.click('.uks-pane [role=switch]');
    await page.click('.uks-pane .uks-step:last-of-type');
    assert.equal(await page.js('test.room.phones.view.status.port'), 8081);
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
});

describe('Songs', { skip }, () => {
  test('browse, inspect, mark, choose who sings and move the entry', async () => {
    const page = await openPage(chromium!, join(import.meta.dirname, 'slider.tsx'));
    const click = (q:string) => page.js(`document.querySelector('${q}').click()`);
    try {
      await page.js('test.showLibrary(true)');
      assert.deepEqual(await page.js('[...document.querySelectorAll(".book-who span")].slice(0,2).map(s=>s.textContent)'), ['Anna: Freddie Mercury','Ola: David Bowie']);
      for (const [language, title] of [['pl', 'Tytuł'], ['en', 'Title']]) {
        await page.js(`test.room.language.host.chooseLanguage("${language}")`);
        const labels = await page.js('[...document.querySelectorAll(".book header button:nth-of-type(2), .book-head button:first-child")].map(b => b.textContent.trim())');
        assert.deepEqual(labels, [title, title]);
      }
      assert.equal(await page.js('test.songs.rowCount()'),420);
      await page.js('document.querySelector(".catalog").focus()');
      await page.key('End');
      assert.equal(await page.js('test.songs.selectedRow()'),419);
      await page.key('Home');
      await click('.book footer button:first-child');
      const before = await page.js('test.songs.markOf(test.songs.songAt(0).id).favourite');
      await click('dialog .book-players button');
      assert.equal(await page.js('test.songs.markOf(test.songs.songAt(0).id).favourite'),!before);
      await click('dialog .close');
      await page.js('document.querySelector(".catalog").focus()');
      await page.key('Enter');
      await click('dialog .book-players button:last-child');
      await click('dialog .go');
      assert.deepEqual(await page.js('test.songs.party().queue.at(-1).singers'),[{ playerId:2, voice:0 }]);
      await click('article:last-child .moves button:nth-child(2)');
      assert.equal(await page.js('test.songs.party().queue[3].id'),5);
      await click('article:last-child .moves button:last-child');
      assert.equal(await page.js('test.songs.party().queue.length'),4);
      await click('.book-head button:first-child');
      assert.equal(await page.js('test.songs.query().sortBy'),'Title');
      await page.js('(() => {const filter=document.querySelector(".filters select");filter.value="Duets";filter.dispatchEvent(new Event("change",{bubbles:true}))})()');
      assert.equal(await page.js('test.songs.rowCount()'),70);
      await click('.filters button');
      assert.equal(await page.js('test.songs.rowCount()'),420);
      await click('.book-who');
      assert.equal(await page.js('document.querySelector("dialog .book-players button").textContent'), 'Freddie Mercury');
      await click('dialog > button:not(.close)');
      await click('dialog .go');
      assert.deepEqual(await page.js('test.songs.party().queue[0].singers.map(s=>s.voice)'),[0,1]);
      assert.deepEqual(await page.js('test.songs.party().queue[0].singers.map(s=>s.playerId)'),[2,1]);
      await click('aside article:first-of-type button');
      assert.equal(await page.js('test.songs.party().requests.length'),0);
      assert.equal(await page.js('test.songs.party().queue.at(-1).guest.name'),'Marta');
      assert.deepEqual(page.complaints,[]);
    } finally { await page.close(); }
  });
});
