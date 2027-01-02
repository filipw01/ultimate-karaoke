/** The one row of controls and the tracks, in a browser: how much room the notes have, that nothing got lost, that mute and solo play something else. */
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';
import pl from '../languages/pl.json' with { type: 'json' };
import { t } from './helpers.ts';
import type { TextKey } from '../src/texts.ts';

const chromium = findChromium();
/** EDITOR_PICTURES=<folder>: how it looks. */
const pictures = process.env['EDITOR_PICTURES'];

describe('the layout, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let page: OpenPage;
  before(async () => void (page = await openPage(chromium!, join(import.meta.dirname, 'browser/editor.tsx'))));
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });
  beforeEach(() => page.size(1440, 900));

  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const open = async (options: object = {}) => {
    await page.js(`test.open(${JSON.stringify(options)})`);
    await wait(250);
  };
  const named = (name: string) => `[aria-label=${JSON.stringify(name)}]`;
  const count = (selector: string) => page.js<number>(`[...document.querySelectorAll(${JSON.stringify(selector)})].filter(one => one.getClientRects().length).length`);
  const box = (selector: string) => page.js<number[]>(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()`);
  /** The names of everything that can be pressed or moved there. */
  const names = (selector: string) => page.js<string[]>(`[...document.querySelectorAll(${JSON.stringify(selector)})].flatMap(one => [...one.querySelectorAll('button, input, select')]).filter(one => one.getClientRects().length).map(one => one.getAttribute('aria-label') ?? one.closest('label')?.title ?? one.textContent)`);
  const press = (selector: string) => page.click(selector);
  const mixes = () => page.js<string[]>(`test.audio.calls.splice(0).filter(call => call.startsWith('mix'))`);
  const shot = async (name: string) => {
    if (!pictures) return;
    mkdirSync(pictures, { recursive: true });
    writeFileSync(join(pictures, `${name}.png`), await page.picture());
  };
  const CLOSED = { panels: { preview: false, inspector: false } };

  test('with both panels closed the notes have most of the window', async () => {
    await open(CLOSED);
    for (const [width, height, least] of [[1440, 900, 0.6], [1280, 720, 0.52]] as const) {
      await page.size(width, height);
      const notes = (await box('.uke-head-notes'))[3]!;
      assert.ok(notes / height >= least, `${Math.round(notes / height * 1000) / 10} % at ${width}×${height}`);
      console.log(`notes: ${Math.round(notes / height * 1000) / 10} % at ${width}×${height}`);
      await shot(`closed-${width}`);
    }
  });

  test('the names stand beside their tracks', async () => {
    await open(CLOSED);
    const check = async (vocalsShown: boolean, musicShown: boolean) => {
      const [, top] = await box('.uke-roll');
      const [notes, lyrics, vocals, music] = await page.js<number[][]>(`[...document.querySelectorAll('.uke-head')].map(one => { const r = one.getBoundingClientRect(); return [r.top, r.bottom]; })`);
      const tracks = await page.js<Record<string, number>>(`test.tracks(${vocalsShown}, ${musicShown})`);
      const from = (y: number) => Math.round(y - top!);
      assert.deepEqual({
        notesTop: from(notes![0]!), notesBottom: from(lyrics![0]!), waveTop: from(vocals![0]!), musicTop: from(music![0]!), vocals: Math.round(vocals![1]! - vocals![0]!),
      }, Object.fromEntries(Object.entries(tracks).map(([name, y]) => [name, Math.round(y)])));
    };
    await check(true, true);
    await press(named(t('editor.track_fold', 'Vocals')));
    await check(false, true);
    await press(named(t('editor.track_fold', 'Music')));
    await check(false, false);
    await shot('folded');
    for (const name of ['Vocals', 'Music']) await press(named(t('editor.track_open', name)));
    await check(true, true);
  });

  test('mute and solo are what the sound is told to play', async () => {
    await open(CLOSED);
    await mixes();
    await press(named('Solo: Vocals'));
    await press(named('Mute: Vocals'));
    await press(named('Mute: Vocals'));
    await press(named('Solo: Music'));
    await press(named('Solo: Music'));
    await press(named('Mute: Music'));
    await press(named('Mute: Vocals'));
    assert.deepEqual(await mixes(), ['mix original 0.8', 'mix instrumental 0.8', 'mix original 0.8', 'mix instrumental 0.8', 'mix original 0.8', 'mix vocals 0.8', 'mix vocals 0']);
  });

  test('a song without separate sounds says so and has no buttons for them', async () => {
    await open({ ...CLOSED, sources: { has_vocals: false } });
    assert.match(await page.js('document.querySelector(".uke-one-sound").textContent'), /Vocals not separated/);
    assert.equal(await count('.uke-one-sound button'), 1, 'only the fold');
    await shot('no-stems');
    await open({ ...CLOSED, missing: ['instrumental'] });
    assert.match(await page.js('document.querySelector(".uke-heads").textContent'), /Original.*not separate/);
    assert.deepEqual([await count(named('Solo: Vocals')), await count(named('Mute: Vocals')), await count(named('Mute: Original')), await count(named('Solo: Original'))], [1, 0, 1, 0]);
    await mixes();
    await press(named('Solo: Vocals'));
    await press(named('Mute: Original'));
    assert.deepEqual(await mixes(), ['mix original 0.8', 'mix vocals 0.8']);
  });

  // ──── Nothing got lost ────

  /** Every control of the five rows there were, and where it is now. */
  const ALWAYS: Record<string, readonly TextKey[]> = {
    '.uke-top': ['editor.back', 'editor.undo', 'editor.redo', 'editor.preview', 'editor.inspector', 'editor.done_next'],
    '.uke-menu': [
      'editor.previous_song', 'editor.next_song', 'editor.mark_done', 'editor.save', 'editor.find', 'editor.tags', 'editor.duet_make', 'editor.text', 'editor.fix_spaces',
      'editor.notes', 'editor.backups', 'editor.files', 'editor.process_again', 'editor.jump_start', 'editor.jump_gap', 'editor.waveform', 'editor.help', 'editor.layout',
    ],
    '.uke-transport': ['editor.tool_select', 'editor.tool_blade', 'editor.snapping', 'editor.play', 'editor.loop', 'editor.follow', 'editor.speed', 'editor.mute', 'editor.volume', 'editor.zoom', 'editor.zoom_whole_hint', 'editor.zoom_line_hint', 'editor.zoom_close_hint'],
    '.uke-heads': ['editor.mic', 'editor.vocal_trace', 'editor.pitch_line', 'editor.tones', 'editor.metronome'],
  };
  const has = (all: readonly string[], keys: readonly TextKey[], where: string) =>
    assert.deepEqual(keys.map(key => t(key)).filter(name => !all.some(one => one.startsWith(name))), [], `${where} has: ${all.join(', ')}`);

  test('every control there was can be reached', async () => {
    await open({ app: true });
    await press(named('More'));
    for (const [where, keys] of Object.entries(ALWAYS)) has(await names(where), keys, where);
    await shot('menu');
    await page.key('Escape');
    assert.equal(await count('.uke-menu'), 0);

    await press(named(t('editor.song_settings')));
    has(await names('.uke-settings'), ['editor.tap', 'editor.start', 'editor.end', 'editor.help_align', 'editor.downbeat', 'editor.tags'], 'the song');
    const song = await names('.uke-settings');
    assert.ok(song.some(name => name.startsWith('GAP')) && song.some(name => name.startsWith('BPM')), song.join());
    await shot('song');

    // What is there only in use
    await press(named(t('editor.vocal_trace')));
    has(await names('.uke-heads'), ['editor.trace_shown'], 'the trace');
    await press(named(t('editor.mic')));
    await wait(200);
    has(await names('.uke-heads'), ['editor.mic_which', 'editor.mic_gain', 'editor.tolerance'], 'singing');
    assert.equal(await count(`.uke-heads ${named(t('editor.mic_level'))}`), 1);
    await shot('singing');
  });

  test('what was sung can be shown, cleared and exported', async () => {
    await open({ ...CLOSED, sing: true });
    await press(named(t('editor.mic')));
    await press(named(t('editor.play')));
    await wait(1500);
    await press(named(t('editor.pause')));
    has(await names('.uke-heads'), ['editor.sung_shown', 'editor.sung_clear', 'editor.sung_export'], 'sung');
    await shot('sung');
  });

  /** The analysis never ends, so what waits for it stays. */
  const waiting = async () => {
    await page.js(`test.audio.vocalTrace = test.audio.pitchLine = () => new Promise(() => {}); 0`);
    await press('.uke-named:nth-child(1) > button');
    await press('.uke-named:nth-child(2) > button');
    await wait(100);
  };
  const rows = () => page.js<[string, number, number][]>(`[...document.querySelectorAll('.uke-named')].map(one => { const r = one.getBoundingClientRect(); return [one.querySelector('.ellipsis').textContent, Math.round(r.top), Math.round(r.height)]; })`);

  test('the switches beside the notes have their names, and what waits says so where it stands', async () => {
    await open(CLOSED);
    const before = await rows();
    assert.deepEqual(before.map(([name]) => name), (['editor.vocal_trace', 'editor.pitch_line', 'editor.mic', 'editor.tones', 'editor.metronome'] as const).map(key => t(key)));
    await shot('names');
    await waiting();
    assert.deepEqual(await rows(), before, 'nothing moves');
    assert.deepEqual(await page.js(`[...document.querySelectorAll('.uke-named [role=status]')].map(one => one.textContent)`), [t('editor.voice_waits'), t('editor.voice_waits')]);
    assert.equal(await count('.uke-named [aria-busy=true] .uke-spinner'), 2);
    assert.deepEqual(await page.js(`[...document.querySelectorAll('.uke-named .ellipsis')].filter(one => one.scrollWidth > one.clientWidth).map(one => one.textContent)`), [], 'nothing is cut off');
    await shot('names-waiting');
  });

  test('START and END can be taken away; doubts are settled in the inspector; a finished song becomes a draft again', async () => {
    await open({ doubts: true, headers: '#START:0.5\n#END:50000\n' });
    await press(named(t('editor.song_settings')));
    has(await names('.uke-settings'), ['editor.start_remove', 'editor.end_remove'], 'the song');
    await press('.uke-tabs button:nth-child(3)');
    has(await names('.uke-inspector'), ['editor.doubt_fine', 'editor.doubts_fine'], 'the list');
    await press('.uke-look button');
    await press(named(t('editor.doubt_fine')));
    assert.equal(await count('.uke-look'), 0);
    await press(named(t('editor.mark_done')));
    await wait(200);
    await press(named('More'));
    has(await names('.uke-menu'), ['editor.mark_draft'], 'the menu');
    await page.key('Escape');
  });

  test('a duet, and edited vocals', async () => {
    await open({ ...CLOSED, duet: true, edited: true });
    await press(named(t('editor.tones')));
    has(await names('.uke-heads'), ['editor.tones_whose', 'editor.edited_heard'], 'the tracks');
    assert.deepEqual(await page.js(`[...document.querySelectorAll('.uke-singers button')].map(one => one.textContent)`), ['Ann', 'Ben']);
    await press('.uke-singers button:nth-of-type(2)');
    assert.equal(await page.js(`document.querySelector('.uke-singers button:nth-of-type(2)').ariaPressed`), 'true');
    await mixes();
    await press(named(t('editor.edited_heard')));
    await press(named(t('editor.edited_heard')));
    assert.deepEqual(await mixes(), ['mix vocals 0.8', 'mix edited 0.8']);
    await press(named('More'));
    has(await names('.uke-menu'), ['editor.voice_names'], 'the menu');
    await page.key('Escape');
    await shot('duet');
  });

  test('the menu: up and down go through it, a press elsewhere closes it, and its keys do not reach the notes', async () => {
    await open(CLOSED);
    await press(named('More'));
    await page.js(`dispatchEvent.call(document.activeElement, new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true }))`);
    assert.equal(await page.js(`document.activeElement.getAttribute('aria-label')`), t('editor.save'));
    await press('.uke-roll canvas');
    assert.equal(await count('.uke-menu'), 0);
    await press(named('More'));
    await press(named(t('editor.find')));
    assert.equal(await page.js(`document.activeElement.closest('.uke-find') !== null`), true, 'the field has the keyboard');
  });

  /** Nothing stands out of its row or over its neighbour, and the side panel has room for what is in it. */
  const fits = async (where: string) => {
    const outside = await page.js<string[]>(`[...document.querySelectorAll('.uke-toolbar')].flatMap(row => { const r = row.getBoundingClientRect(); return [...row.querySelectorAll('button, select, input')].filter(one => { const b = one.getBoundingClientRect(); return b.width && (b.right > r.right + 1 || b.left < r.left - 1); }).map(one => one.ariaLabel); })`);
    assert.deepEqual(outside, [], where);
    const middle = await page.js<number[]>(`['.uke-left', '.uke-middle', '.uke-right'].flatMap(one => { const inside = [...document.querySelector(one).children].filter(child => child.getClientRects().length).map(child => child.getBoundingClientRect()); return [inside[0].left, inside.at(-1).right]; })`);
    assert.deepEqual(middle, middle.toSorted((a, b) => a - b), `the three groups do not overlap at ${where}: ${middle}`);
    const [lyrics, inspector] = [(await box('.uke-lyrics'))[3]!, (await box('.uke-inspector'))[3]!];
    assert.ok(lyrics > 100 && inspector > 150, `${where}: the lines ${lyrics}, the inspector ${inspector}`);
  };

  test('in Polish nothing is cut off in the rows and the names', async () => {
    await page.js(`globalThis.english = { ...TEXTS }; Object.assign(TEXTS, ${JSON.stringify(pl)}); 0`);
    for (const missing of [[], ['instrumental']]) {
      await open({ app: true, doubts: true, edited: true, duet: true, missing, panels: { preview: true, inspector: true } });
      await waiting();
      await press('.uke-named:nth-child(4) > button');
      for (const [width, height] of [[1440, 900], [1280, 720], [1024, 768]] as const) {
        await page.size(width, height);
        const cut = await page.js<string[]>(`[...document.querySelectorAll('.uke-toolbar .uke-tool, .uke-head-name > b, .uke-head > b, .uke-switches, .uke-none, .uke-tempo, .uke-named, .uke-named .ellipsis:not(.uke-tones-of *)')].filter(one => one.getClientRects().length && (one.scrollWidth > one.clientWidth + 1 || one.scrollHeight > one.clientHeight + 3)).map(one => one.className + ' ' + one.textContent)`);
        assert.deepEqual(cut, [], `${width}×${height}`);
        const lines = await page.js<number[]>(`[...document.querySelectorAll('.uke-head:not(.uke-head-notes) .uke-switches')].map(one => new Set([...one.children].map(child => Math.round(child.getBoundingClientRect().top / 15))).size)`);
        assert.ok(lines.every(n => n === 1), `the buttons of a track stand in one line: ${lines}`);
        await fits(`${width}×${height}`);
        await shot(`polish-${missing.length}-${width}`);
      }
    }
    await page.js('Object.assign(TEXTS, english); 0');
  });

  test('small and large, with both panels', async () => {
    await open({ panels: { preview: true, inspector: true }, duet: true, doubts: true });
    for (const [width, height] of [[1440, 900], [1280, 720], [1024, 768], [2560, 1440]] as const) {
      await page.size(width, height);
      await wait(100);
      await fits(`${width}×${height}`);
      await shot(`both-${width}`);
    }
  });
});
