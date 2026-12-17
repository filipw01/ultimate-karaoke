import assert from 'node:assert/strict';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from './browser/chromium.ts';
import type { OpenPage } from './browser/chromium.ts';

const chromium = findChromium();
const skip = chromium ? false : 'there is no Chromium: give its path in CHROMIUM';

describe('in a browser', { skip }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/players.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  const calls = () => page.js<string[]>('test.calls()');
  /** Its name for screen readers, else its text. Dimmed ones with a "–" before them. */
  const buttons = () => page.js<string[]>(`[...document.querySelectorAll('#app button')].map(b => (b.disabled ? '–' : '') + (b.getAttribute('aria-label') ?? b.textContent))`);
  const focus = () => page.js<string>('document.activeElement.tagName');
  const stage = (code: string) => page.js(`(async () => { const { stage, pass } = test; ${code} })()`);
  const start = () => stage('stage.load(test.SONG); stage.loaded(); await stage.play(); pass(4); test.calls();');
  const named = (name: string) => `#app button[aria-label^="${name}"]`;

  describe('the bar over the game', () => {
    const PAUSE = 'Pause (Space)';
    const CONTINUE = 'Continue (Space)';
    const STOP = 'Stop and show the scores (Esc)';
    const FORWARD = 'Skip 10 s ahead (→)';
    const TO_LYRICS = 'Jump to just before the next lyrics — offered during a long intro or break (Shift+→)';
    const SPEED = 'Speed — slower to practise a song (the pitch stays the same). Back to 1× with every new song.';
    beforeEach(async () => {
      await page.js(`test.show(null); test.desk.setVolume(0.8)`);
      await stage('stage.load(test.SONG); stage.loaded(); test.calls();');
      await page.js(`test.show('bar')`);
    });

    test('what it shows in each state', async () => {
      const shown: Record<string, unknown> = {};
      const look = async () => void (shown[await page.js<string>('test.stage.view.state')] = await buttons());
      await stage('await stage.cancelLoad()');
      await look();
      await stage('stage.load(test.SONG); stage.loaded()');
      for (const next of ['', 'await stage.getReady()', 'await stage.play()', 'pass(4)', 'await stage.pause()', 'await stage.stop()']) {
        await stage(next);
        await look();
      }
      assert.deepEqual(shown, {
        Idle: [], Loaded: [], Preview: [], Countdown: [], Playing: [PAUSE, STOP, FORWARD, TO_LYRICS, SPEED], Paused: [CONTINUE, STOP, FORWARD, TO_LYRICS, SPEED],
        Score: ['Back to DJ window'],
      });
    });

    test('each button calls its command, keeps no focus and does not answer the keys', async () => {
      await start();
      for (const [name, expected] of [['Skip 10', ['skipTo 11']], ['Jump', ['skipTo 18']], ['Pause', ['pause']], ['Continue', ['resume']], ['Stop', ['stop']]] as const) {
        await page.click(named(name));
        assert.deepEqual([await calls(), await focus()], [expected, 'BODY'], name);
        for (const key of [' ', 'Enter', 'Escape']) await page.key(key);
        assert.deepEqual(await calls(), [], `${name}: "${key(name)}" is the layer's`);
      }
      await page.click('#app .ukd-bar button');
      assert.deepEqual([await calls(), await focus()], [['back to the DJ'], 'BODY']);
    });
    const key = (name: string) => (name === 'Stop' ? 'Escape' : 'Space');

    test('"Skip to lyrics" is dimmed while nothing is to be skipped', async () => {
      await start();
      await stage('pass(19)');
      assert.ok((await buttons()).includes(`–${TO_LYRICS}`));
      await page.click(named('Jump'));
      assert.deepEqual(await calls(), []);
    });

    test('the speed menu', async () => {
      await start();
      await page.click(named('Speed'));
      assert.deepEqual([(await buttons()).slice(5), await focus()], [['1×', '0.9×', '0.8×', '0.7×'], 'BODY']);
      const place = await page.js<number[]>(`(() => {
        const [button, menu] = ['.ukd-popup', '.menu'].map(one => document.querySelector('#app ' + one).getBoundingClientRect());
        return [menu.left - button.left, menu.top - button.bottom].map(Math.round);
      })()`);
      assert.deepEqual(place, [0, 4], 'under its button, whatever is around the bar');
      await page.click('#app .menu button:nth-of-type(3)');
      assert.deepEqual([await calls(), (await buttons()).length, await focus()], [['setSpeed 0.8'], 5, 'BODY']);
      assert.equal(await page.js(`document.querySelector(${JSON.stringify(named('Speed'))}).textContent`), '0.8×');
      await page.click(named('Speed'));
      await page.js(`document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))`);
      assert.equal((await buttons()).length, 5, 'a press beside it closes it');
    });

    test('the song\'s volume', async () => {
      await start();
      await page.drag('#app .knob', -60);
      const sent = await calls();
      assert.ok(sent.length > 0 && sent.every(call => call.startsWith('setVolume')), sent.join());
      const gain = await page.js<number>('test.desk.view.output.game.gain');
      assert.ok(gain < 0.6, String(gain));
      assert.equal(await page.js(`document.querySelector('#app .ukd-value').textContent`), `${Math.round(gain * 100)} %`);
      assert.equal(await focus(), 'BODY');
    });

    test('a command that is refused is told', async () => {
      await start();
      await stage(`stage.refuses = 'Not now'`);
      await page.click(named('Stop'));
      assert.match((await calls()).join(), /Not now/);
    });

    test('it listens to the levels only while a song is there', async () => {
      assert.equal(await page.js('test.listening'), 0);
      await start();
      assert.equal(await page.js('test.listening'), 1);
      await stage('await stage.stop()');
      assert.equal(await page.js('test.listening'), 0);
    });
  });

  describe('the bar of the sync test', () => {
    const KNOB = '#app .ukd-bar .knob';
    const latency = () => page.js<number>('test.desk.view.output.latencyMs');
    beforeEach(async () => {
      await page.js(`(async () => { test.show(null); await test.desk.setLatency(100); await test.desk.startSyncTest(); test.show('sync'); test.calls(); })()`);
    });

    test('its fader moves the latency: at once with the arrow keys, and with the mouse', async () => {
      assert.equal(await page.js(`document.activeElement === document.querySelector('${KNOB}')`), true);
      await page.key('ArrowRight');
      assert.deepEqual(await calls(), ['setLatency 115']);
      await page.key('ArrowLeft');
      assert.deepEqual(await calls(), ['setLatency 100']);
      await page.drag(KNOB, 80);
      const sent = await calls();
      assert.ok(sent.length > 0 && sent.every(call => call.startsWith('setLatency')), sent.join());
      assert.equal(await latency(), 300);
      assert.equal(await page.js(`document.querySelector('#app .ukd-value').textContent`), '300 ms');
    });

    test('its button ends the test', async () => {
      assert.deepEqual(await buttons(), ['Stop test']);
      await page.click('#app .ukd-bar button');
      assert.deepEqual([await calls(), await buttons()], [['stopSyncTest'], []]);
    });
  });

  test('why a microphone is not simply there: on the card and in the list, red only when it is not heard', async () => {
    await page.js(`test.show('input')`);
    const notes = () => page.js<string[]>(`[...document.querySelectorAll('#app .ukd-mic > p[role=status]')].map(p => p.className + ': ' + p.textContent)`);
    assert.deepEqual(await notes(), []);
    await page.js(`test.desk.setNotes({ 'USB Mic': { text: 'Shared', blocked: false }, 'USB Mic (2)': { text: 'In use by zoom', blocked: true } })`);
    assert.deepEqual((await notes()).sort(), ['small muted: Shared', 'small muted: Shared', 'small ukd-missing: In use by zoom']);
    await page.click('#app .ukd-mic .dropdown button');
    const taken = await page.js<string[]>(`[...document.querySelectorAll('#app .list .ukd-choice-note')].map(note => note.textContent)`);
    assert.deepEqual(taken, [...Array(3).fill('Shared'), ...Array(3).fill('In use by zoom')]);
    await page.js(`test.desk.setNotes({}); test.calls()`);
    assert.deepEqual(await notes(), []);
  });

  test('an output that is gone: the list shows what plays instead and says why, until the chosen one is chosen again', async () => {
    await page.js(`test.show('output'); test.calls(); globalThis.all = test.desk.speakers`);
    const game = () => page.js<[string, string | null]>(`(() => {
      const card = document.querySelector('#app .card');
      return [card.querySelector(".dropdown button").textContent, card.querySelector("p[role=status]")?.textContent ?? null];
    })()`);
    assert.deepEqual(await game(), ['Built-in Audio Analog Stereo (default)', null]);
    await page.js(`test.desk.plug(test.desk.devices, [])`);
    assert.deepEqual(await game(), ['Built-in Audio Analog Stereo', 'Built-in Audio Analog Stereo is not connected: nothing can be heard.'], 'nothing plays: the choice');
    assert.equal(await page.js(`document.querySelector('#app .card p[role=status]').className`), 'small ukd-missing');
    await page.js(`test.desk.plug(test.desk.devices, all.slice(1))`);
    assert.deepEqual(await game(), ['HDMI — BenQ MX525', 'Built-in Audio Analog Stereo is not connected: HDMI — BenQ MX525 plays until it is back.']);
    assert.equal(await page.js(`document.querySelector('#app .card p[role=status]').className`), 'small muted');
    await page.js(`test.desk.plug(test.desk.devices, [all[1], all[0]])`);
    assert.deepEqual(await game(), ['HDMI — BenQ MX525', 'Built-in Audio Analog Stereo is back: choose it to play there again. Until then HDMI — BenQ MX525 plays.']);
    await page.click('#app .card .dropdown button');
    await page.click('#app .list button:nth-of-type(2)');
    assert.deepEqual(await calls(), ['chooseOutput Game alsa/speakers|0']);
    assert.deepEqual(await game(), ['Built-in Audio Analog Stereo (default)', null]);
    await page.js(`test.desk.plug(test.desk.devices, all); test.show(null); test.calls()`);
  });

  test('the phone\'s DJ page: its addresses while the songbook runs, and whether it asks for the PIN', async () => {
    await page.js(`(async () => { test.show('songbook'); await test.book.setPinEnabled(false); await test.book.start(); })()`);
    const seen = () => page.js<string[]>(`[...document.querySelectorAll('#app .ukd-address.small')].map(p => p.previousElementSibling.textContent + '\\n' + p.textContent)`);
    const addresses = 'http://192.168.1.23:8090/dj\nhttp://10.8.0.2:8090/dj';
    assert.deepEqual(await seen(), [`DJ page for your phone:\n${addresses}`]);
    await page.click('#app [role=switch][aria-label="Party PIN"]');
    assert.deepEqual(await seen(), [`DJ page for your phone (it asks for the PIN):\n${addresses}`]);
    await page.js('test.book.stop()');
    assert.deepEqual(await seen(), []);
    await page.js(`test.show(null); test.calls()`);
  });

  test('the buttons of the Game Player card: Stop and Skip only while there is something to stop', async () => {
    await page.js(`test.show(null)`);
    await stage('stage.load(test.SONG)');
    await page.js(`test.show('card')`);
    const shown = () => page.js<string[]>(`[...document.querySelectorAll('#app .ukd-player > .ukd-transport > button')].map(b => (b.disabled ? '–' : '') + b.getAttribute('aria-label').replace(/ \\(.*/, ''))`);
    assert.deepEqual(await shown(), ['–Play']);
    await stage('stage.loaded()');
    assert.deepEqual(await shown(), ['Play']);
    await start();
    assert.deepEqual(await shown(), ['Pause', 'Stop — show the scores', 'Skip 10 s ahead']);
    await stage('await stage.stop()');
    assert.deepEqual(await shown(), ['Play again from the start']);
  });

  describe('the song\'s fader on the Game Player card', () => {
    const KNOB = '#app .ukd-mix-row .knob';
    const NONE = 'inset(0px calc(100% + 1px) 0px 0px)';
    const lit = () => page.js<string>(`document.querySelector('#app .ukd-mix-row .segments-of:not(.dim)').style.clipPath`);
    beforeEach(async () => {
      await page.js(`test.show(null); test.desk.setVolume(0.8)`);
      await start();
      await page.js(`test.show('card')`);
    });

    test('drag, arrow keys and double click set the volume; unlike on the bar it keeps the focus', async () => {
      await page.drag(KNOB, -50);
      const dragged = await page.js<number>('test.desk.view.output.game.gain');
      assert.ok(dragged < 0.7, String(dragged));
      assert.equal(await focus(), 'DIV');
      await calls();
      await page.key('ArrowRight');
      assert.equal((await calls()).length, 1);
      assert.ok(Math.abs(await page.js<number>('test.desk.view.output.game.gain') - dragged - 0.02) < 1e-9);
      await page.js(`document.querySelector('${KNOB}').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
      assert.equal(await page.js('test.desk.view.output.game.gain'), 0.8);
    });

    test('its level is the song as it is heard: none at volume 0', async () => {
      const hear = () => page.js(`new Promise(done => { test.stage.hear([]); requestAnimationFrame(() => requestAnimationFrame(done)); })`);
      await hear();
      assert.notEqual(await lit(), NONE);
      await page.js(`test.desk.setVolume(0)`);
      await page.js(`test.show(null); test.show('card')`);
      await hear();
      assert.equal(await lit(), NONE);
    });

    test('one listener for the song and the singers, gone with the card', async () => {
      assert.equal(await page.js('test.listening'), 1);
      await page.js('test.show(null)');
      assert.equal(await page.js('test.listening'), 0);
    });
  });
});
