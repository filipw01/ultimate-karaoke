import assert from 'node:assert/strict';
import { after, before, describe, test } from 'node:test';
import { findChromium } from '../../sofa/test/browser/chromium.ts';
import { openWindows } from './browser/open.ts';

const chromium = findChromium();

describe('lyrics and the USDB account, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let on: Awaited<ReturnType<typeof openWindows>>;
  before(async () => void (on = await openWindows(chromium!)));
  after(async () => {
    const complaints = on?.page.complaints ?? [];
    await on?.page.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  describe('versions of the lyrics', () => {
    const MATCH = {
      asked: { artist: 'ABBA', title: 'Honey' }, found: { artist: 'Somebody Else', title: 'Honey', album: '', duration: null, id: 13 }, same_artist: false, same_title: true,
    };
    const USE = '.ukc-foot .go';

    test('the filled fields say which is the artist and which the title', async () => {
      await on.show('lyrics');
      assert.deepEqual(
        await on.page.js(`[...document.querySelectorAll('.ukc-asked label')].map(one => [one.textContent, one.querySelector('input').value, one.firstElementChild.offsetHeight > 0])`),
        [['Artist', 'ABBA', true], ['Title', 'Honey', true]],
      );
    });

    test('looked up at once, read, used', async () => {
      await on.show('lyrics');
      assert.deepEqual(await on.calls(), ['searchLyricsOnline p9 ABBA / Honey']);
      assert.deepEqual([await on.count('.ukc-version'), await on.isOff(USE)], [3, false], 'the one found is picked');
      assert.match((await on.text('.ukc-words'))!, /When the lights are low/);
      assert.match((await on.text('.ukc-version:nth-of-type(2)'))!, /Live in Opole · 4:01 · Lines: 7.*Your song is 3:03 long/);
      await on.click('.ukc-version:nth-of-type(2)');
      assert.match((await on.text('.ukc-words'))!, /\(live\)/);
      await on.click(USE);
      assert.deepEqual(await on.told(), ['use 12', 'close']);
    });

    test('the one the song has is marked, and can\'t be used again', async () => {
      await on.show('lyrics', { match: MATCH });
      assert.match((await on.text('.ukc-warn'))!, /lyrics of “Somebody Else – Honey” now. You asked for “ABBA – Honey”/);
      assert.match((await on.text('.ukc-version.on'))!, /Somebody Else.*In use/);
      assert.equal(await on.isOff(USE), true);
    });

    test('nothing that fits: none is picked; other words are only for the search', async () => {
      await on.show('lyrics', {}, 'engine => { engine.lyrics = test.lyricsOf(false); }');
      assert.deepEqual([await on.isOff(USE), await on.count('.ukc-version.on')], [true, 0]);
      assert.match((await on.text('.ukc-list'))!, /No exact match/);
      await on.calls();
      await on.type('.ukc-asked label:nth-child(2) input', 'Honey Honey');
      await on.click('form .button');
      assert.deepEqual(await on.calls(), ['searchLyricsOnline p9 ABBA / Honey Honey']);
    });

    test('what goes wrong is told in the window', async () => {
      await on.show('lyrics', { refuses: true }, 'engine => { engine.failures.searchLyricsOnline = "lrclib.net does not answer"; }');
      assert.equal(await on.text('[role="alert"]'), 'lrclib.net does not answer');
      await on.click('form .button');
      assert.equal(await on.count('[role="alert"]'), 0);
      await on.click(USE);
      assert.deepEqual([await on.text('[role="alert"]'), await on.told(), await on.count('dialog')], ['The song is being made', ['use 11'], 1]);
    });
  });

  describe('the USDB account', () => {
    const NAME = '[autocomplete="username"]';
    const PASSWORD = '[type="password"]';

    test('in and out; the password doesn\'t stay in the page', async () => {
      await on.show('usdb');
      assert.equal(await on.isOff('.go'), true);
      await on.type(NAME, 'singer');
      await on.type(PASSWORD, 'secret');
      await on.click('.go');
      assert.deepEqual(await on.calls(), ['getUsdbAccount', 'setUsdbAccount singer (with a password)']);
      assert.match((await on.text('section'))!, /Signed in as singer/);
      await on.click('[data-do="sign-out"]');
      assert.deepEqual(await on.calls(), ['setUsdbAccount - -']);
      assert.deepEqual([await on.value(PASSWORD), await on.value(NAME)], ['', 'singer']);
    });

    test('a wrong password is told, what was typed stays', async () => {
      await on.show('usdb', {}, 'engine => { engine.failures.setUsdbAccount = "USDB says no"; }');
      await on.type(NAME, 'singer');
      await on.type(PASSWORD, 'wrong');
      await on.click('.go');
      assert.deepEqual([await on.text('[role="alert"]'), await on.value(PASSWORD)], ['USDB says no', 'wrong']);
    });

    test('with the app\'s own login, if it has one', async () => {
      await on.show('usdb');
      assert.equal(await on.count('[data-do="of-app"]'), 0);
      await on.show('usdb', { ofApp: true });
      await on.click('[data-do="of-app"]');
      assert.match((await on.text('section'))!, /Signed in as singer/);
    });
  });
});
