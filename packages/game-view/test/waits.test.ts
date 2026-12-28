/** A wait of 4 s or more before a line is counted down (docs/ui, rule 2): beside the next line, then above the coming one. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { GameMessage, LaneInfo, NoteTrack } from '../src/index.ts';
import { apartLayout, gameLayout, lineTop, pairsLayout } from '../src/layout.ts';
import { goesOnAt, WAIT_SEC } from '../src/lyrics.ts';
import { BASELINE } from '../src/painter.ts';
import { rowPlan } from '../src/rows.ts';
import { DEFAULT_THEME } from '../src/theme.ts';
import { frame, laneOf, line, note, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

/** A beat is 0.1 s; every line is 1 s long. */
const words = (...at: [beat: number, text: string][]) => track(...at.map(([beat, text]) => line(note(beat, 10, 0, text))));
const TEXTS: Record<string, string> = { 'display.in': 'in {0} s', 'display.goes_on': 'goes on in {0} s', 'display.starts_in': 'start in {0} s', 'display.together': 'together' };
const t = (key: string) => TEXTS[key] ?? key;
const COUNT = /(^ · in|^goes on in|^start in) \d+ s$/;

interface Scene { sec?: number; lanes?: LaneInfo[]; speed?: number; size?: readonly [number, number]; more?: GameMessage[] }
const drawn = (tracks: NoteTrack[], { sec = 0.5, lanes = [laneOf(1)], speed = 1, size: [width, height] = [1920, 1080], more = [] }: Scene = {}) =>
  frame(screenAfter(songOf(tracks, lanes), stageOf('Playing'), ...more, tickAt(sec, { running: false, speed })), sec, { t, width, height });
type Drawn = ReturnType<typeof drawn>;
const counts = (ctx: Drawn) => ctx.texts().filter(text => COUNT.test(text));
/** The line as a main line, not on a note's bar. */
const main = (ctx: Drawn, text: string) => ctx.text(text).filter(p => p.font.startsWith('700'));
const next = (ctx: Drawn, text: string) => ctx.text(text).filter(p => p.font.startsWith('600'));
const at = (p: { args: unknown[] }) => [p.args[1], p.args[2]];
const px = (font: string) => Number(/([\d.]+)px/.exec(font)![1]);
const bar = (ctx: Drawn) => ctx.in(DEFAULT_THEME.leadIn).filter(p => p.call === 'fill' && p.rects.length === 1 && p.rects[0]![3]! < 20);

describe('when a wait is announced', () => {
  const after = (gap: number) => words([0, 'a'], [10 + gap, 'b']);
  test('from 4 s, counted from the end of the line before', () => {
    assert.equal(WAIT_SEC, 4);
    assert.equal(goesOnAt(after(39), 1, 0, 0.1), null, '3.9 s');
    assert.deepEqual(goesOnAt(after(40), 1, 0, 0.1), { beat: 50, sec: 40 * 0.1 }, '4 s');
    // 4 s of beats that are a little less than 4 in floating point
    assert.ok(goesOnAt(words([0, 'a'], [70, 'b']), 1, 0, 4 / 60));
  });
  test('the first line: from the song\'s start', () => {
    assert.equal(goesOnAt(words([39, 'a']), 0, 0, 0.1), null);
    assert.equal(goesOnAt(words([40, 'a']), 0, 0, 0.1)!.beat, 40);
    assert.equal(goesOnAt(words([40, 'a']), 0, 20, 0.1), null, 'the song starts later');
  });
  test('nothing after the last line', () => assert.equal(goesOnAt(after(100), 2, 0, 0.1), null));
  test('as heard: at another speed', () => {
    assert.equal(goesOnAt(after(79), 1, 0, 0.05), null, 'twice as fast');
    assert.equal(goesOnAt(after(80), 1, 0, 0.05)!.sec, 4);
    assert.equal(goesOnAt(after(20), 1, 0, 0.2)!.sec, 4, 'half as fast');
  });
});

describe('the count', () => {
  const song = [words([0, 'first'], [160, 'back'], [180, 'after'])];
  test('while the line before is sung: beside the next line, a shade quieter, and no words move', () => {
    const ctx = drawn(song);
    assert.deepEqual(counts(ctx), [' · in 16 s']);
    const count = ctx.text(' · in 16 s')[0]!, coming = next(ctx, 'back')[0]!;
    const short = drawn([words([0, 'first'], [30, 'back'])]);
    assert.deepEqual([at(main(ctx, 'first')[0]!), at(coming)], [at(main(short, 'first')[0]!), at(next(short, 'back')[0]!)], 'where they are without a wait');
    assert.equal(count.args[2], coming.args[2]);
    // Centred words of four letters, each half as wide as the font is high
    assert.equal(count.args[1], (coming.args[1] as number) + px(coming.font), 'after the words');
    assert.notEqual(count.color, coming.color);
    assert.equal(main(ctx, 'first')[0]!.alpha, 1);
  });
  test('once that line is over: the coming one is dimmed, the count above it, until the bar takes its place', () => {
    const ctx = drawn(song, { sec: 2 });
    assert.deepEqual(counts(ctx), ['goes on in 14 s']);
    assert.deepEqual([main(ctx, 'back')[0]!.alpha, next(ctx, 'after')[0]!.alpha], [0.5, 0.5], 'the next line is no brighter');
    assert.equal(bar(ctx).length, 0);
    const later = drawn(song, { sec: 8 });
    assert.deepEqual(counts(later), ['goes on in 8 s']);
    assert.deepEqual([at(main(later, 'back')[0]!), at(later.text('goes on in 8 s')[0]!)], [at(main(ctx, 'back')[0]!), at(ctx.text('goes on in 14 s')[0]!)], 'a digit less moves nothing');
    assert.deepEqual(counts(drawn(song, { sec: 12.9 })), ['goes on in 4 s']);
    const soon = drawn(song, { sec: 13.1 });
    assert.deepEqual([counts(soon), bar(soon).length, main(soon, 'back')[0]!.alpha], [[], 1, 1]);
    assert.deepEqual(at(main(soon, 'back')[0]!), at(main(ctx, 'back')[0]!));
  });
  test('a short wait says nothing, and nothing after the last line', () => {
    for (const sec of [0.5, 2, 4, 40]) assert.deepEqual(counts(drawn([words([0, 'first'], [49, 'back'])], { sec })), [], `${sec}`);
    for (const sec of [17.5, 18.5, 60]) assert.deepEqual(counts(drawn(song, { sec })), [], `${sec}`);
  });
  test('the intro has its own words', () => {
    const ctx = drawn([words([100, 'late'])], { sec: 1 });
    assert.deepEqual(counts(ctx), ['start in 9 s']);
    assert.equal(main(ctx, 'late')[0]!.alpha, 0.5);
  });
  test('as heard at another speed, and frozen while the player is paused', () => {
    assert.deepEqual(counts(drawn(song, { sec: 2, speed: 2 })), ['goes on in 7 s']);
    assert.deepEqual(counts(drawn([words([0, 'first'], [89, 'back'])], { sec: 2, speed: 2 })), []);
    assert.deepEqual(counts(drawn([words([0, 'first'], [50, 'back'])], { sec: 1.2, speed: 0.5 })), ['goes on in 8 s']);
    assert.deepEqual(counts(drawn(song, { sec: 2 })), counts(drawn(song, { sec: 2 })));
  });
  test('hidden words stay hidden, the count shows', () => {
    const ctx = drawn(song, { sec: 2, more: [{ type: 'lyrics', hiding: 'All' }] });
    assert.deepEqual(counts(ctx), ['goes on in 14 s']);
    assert.ok(!ctx.texts().includes('back'));
  });
  test('a long next line and its count get smaller together, inside the room', () => {
    const long = 'x'.repeat(120);
    const ctx = drawn([words([0, 'first'], [100, long])]);
    const coming = next(ctx, long)[0]!, count = ctx.text(' · in 10 s')[0]!, room = gameLayout(1920, 1080, 1).voices[0]!;
    const half = 30 * px(coming.font);
    assert.equal(count.font, coming.font);
    assert.ok((coming.args[1] as number) - half >= room.x - 0.01);
    assert.ok((count.args[1] as number) + 5 * px(count.font) <= room.x + room.width + 0.01);
    assert.ok((count.args[1] as number) >= (coming.args[1] as number) + half - 0.01, 'not on the words');
    assert.ok(px(coming.font) < gameLayout(1920, 1080, 1).nextSize);
  });
});

describe('the count in a duet', () => {
  const lanes = [laneOf(1), laneOf(2, 1)];
  const busy = words(...Array.from({ length: 40 }, (_, i): [number, string] => [i * 12, 'on']));
  test('voices that rest at different times each count their own', () => {
    const tracks = [words([0, 'first'], [300, 'back']), busy];
    const ctx = drawn(tracks, { sec: 11, lanes });
    assert.deepEqual(counts(ctx), ['goes on in 19 s']);
    assert.equal(main(ctx, 'back')[0]!.alpha, 0.5);
    const [top, bottom] = apartLayout(1920, 1080, rowPlan([0, 1]), false).panels!;
    const y = ctx.text('goes on in 19 s')[0]!.args[2] as number;
    assert.ok(y > top!.y && y < top!.y + top!.height && y < bottom!.y);
    assert.deepEqual(counts(drawn(tracks, { sec: 28, lanes })), []);
  });
  test('the same words: at both places, with "together"', () => {
    const same = words([0, 'first'], [100, 'back']);
    const ctx = drawn([same, { ...same, player: 1 }], { sec: 2, lanes });
    assert.deepEqual(counts(ctx), ['goes on in 8 s', 'goes on in 8 s']);
    assert.equal(main(ctx, 'back').length, 2);
    assert.ok(ctx.texts().some(text => text.endsWith(' · together')));
  });
  test('nobody sings here: the voice that comes first is counted', () => {
    const ctx = drawn([words([100, 'one']), words([200, 'two'])], { sec: 1, lanes: [] });
    assert.deepEqual(counts(ctx), ['start in 9 s']);
  });
});

describe('the count is clear of everything', () => {
  const COLORS = ['blue', 'red', 'green', 'yellow', 'purple', 'orange', 'teal', 'white'] as const;
  const singers = (voices: readonly number[]) => voices.map((voice, i) => laneOf(i + 1, voice, 0, { color: COLORS[i]!, phone: true }));
  const long = words([150, 'ÅŻ']);
  const ROOMS = [
    ...Array.from({ length: 8 }, (_, i) => ({ voices: Array<number>(i + 1).fill(0), tracks: [long] })),
    ...[[0, 1], [0, 0, 1], [0, 0, 1, 1], [0, 0, 0, 0, 0, 1, 1, 1], [0, 0, 0, 0, 1, 1, 1, 1]].map(voices => ({ voices, tracks: [long, { ...long, player: 1 }] })),
  ];
  test('of the lanes, the highest letters of the line, and the label, on a large screen and a small one', () => {
    for (const size of [[1920, 1080], [1280, 720]] as const) for (const { voices, tracks } of ROOMS) {
      const what = `${size} ${voices.join('')}`;
      const [w, h] = size;
      const layout = tracks.length > 1 ? apartLayout(w, h, rowPlan(voices), voices.length >= 5) : voices.length > 4 ? pairsLayout(w, h, rowPlan(voices)) : gameLayout(w, h, voices.length);
      const ctx = drawn(tracks, { sec: 1, lanes: singers(voices), size });
      const found = ctx.text('start in 14 s');
      assert.equal(found.length, tracks.length, what);
      found.forEach((count, i) => {
        const room = layout.voices[i]!, baseline = count.args[2] as number, font = px(count.font);
        const clear = (4 * size[1]) / 1080;
        // Inter: accented capitals rise a text size above the baseline, a descender goes 0.235 down
        assert.ok(lineTop(layout, room) + (BASELINE - 1) * layout.lineSize - (baseline + 0.235 * font) >= clear - 0.5, `${what}: on the words`);
        // Its ground may stand over the words box, in the gap to the lanes and no further
        assert.ok(baseline - 0.9 * font >= room.y - 0.45 * layout.unit - 0.5, `${what}: on the lanes`);
        assert.ok(Math.abs(font - 0.9 * layout.unit) < 0.01, `${what}: ${font} px`);
        // A duet apart names its voice at the top left of the room
        const label = layout.panels && ctx.painted.find(p => p.call === 'fillText' && /^[▴▾]/.test(`${p.args[0]}`) && (p.args[2] as number) > room.y && (p.args[2] as number) < room.y + layout.leadIn);
        if (layout.panels) assert.ok(label, what);
        if (label) assert.ok((label.args[1] as number) + [...`${label.args[0]}`].length * 0.5 * px(label.font) < (count.args[1] as number), `${what}: on the label`);
      });
    }
  });
});
