/** A duet with both voices sung: the first voice's words and singers at the top, the second's at the bottom. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { LaneInfo, ScoreMessage, SongMessage } from '../src/index.ts';
import { apartLayout, gameLayout, lineTop } from '../src/layout.ts';
import type { Rect } from '../src/layout.ts';
import { goesOnAt, isOver } from '../src/lyrics.ts';
import { rowPlan } from '../src/rows.ts';
import { DEFAULT_THEME } from '../src/theme.ts';
import { frame, laneOf, line, note, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

const COLORS = ['blue', 'red', 'green', 'yellow', 'purple', 'orange', 'teal', 'white'] as const;
const SIZES = [[1920, 1080], [3840, 2160], [1280, 720], [1024, 768], [2560, 1080]] as const;
const ink = (color: 'blue' | 'red' | 'green') => DEFAULT_THEME.players[color];
/** The words of many: nobody's colour. */
const CREAM = '#ffd9a0';
const singers = (voices: readonly number[], rest: Partial<LaneInfo> = {}) => voices.map((voice, i) => laneOf(i + 1, voice, 0, { color: COLORS[i]!, ...rest }));
/** So many for the first voice, then so many for the second. */
const split = (first: number, second: number): number[] => [...Array<number>(first).fill(0), ...Array<number>(second).fill(1)];
const SPLITS = Array.from({ length: 7 }, (_, a) => a + 1).flatMap(first => Array.from({ length: 8 - first }, (_, b) => split(first, b + 1)));
const of = (voices: readonly number[], [width, height]: readonly [number, number] = [1920, 1080]) =>
  apartLayout(width, height, rowPlan(voices), voices.length >= 5);
const bottomOf = (rect: Rect) => rect.y + rect.height;
const near = (a: number, b: number, what: string) => assert.ok(Math.abs(a - b) < 0.01, `${what}: ${a} ${b}`);

/** A beat is 0.1 s. */
const words = (...at: [beat: number, text: string][]) => track(...at.map(([beat, text]) => line(note(beat, 10, 0, text))));
const duet = [words([0, 'first'], [20, 'again']), words([0, 'second'], [20, 'other'])];
const drawn = (voices: number[], { sec = 0.5, tracks = duet, names = ['Mara', 'Joe'] as const, lane = {} as Partial<LaneInfo>, song = {} as Partial<SongMessage>, speed = 1, hasVideo = true } = {}) => {
  const lanes = singers(voices, lane).map(info => ({ ...info, voiceName: names[info.voice]! }));
  const screen = screenAfter(songOf(tracks, lanes, song), stageOf('Playing', { hasVideo }), tickAt(sec, { running: false, speed }));
  const t = (key: string) => ({ 'display.together': 'together', 'display.goes_on': 'goes on in {0} s', 'book.voice': 'Voice {0}' })[key] ?? key;
  return frame(screen, sec, { t });
};
/** The words of the strip, not those on the notes. */
const lyric = (ctx: ReturnType<typeof drawn>, text: string) => ctx.text(text).filter(p => p.font.startsWith('700'));
const yOf = (ctx: ReturnType<typeof drawn>, text: string) => lyric(ctx, text).map(p => Number(p.args[2]));

describe('where things are', () => {
  test('from the top: words, first voice, second voice, words, the time; lanes equally high and on nothing', () => {
    for (const size of SIZES) for (const voices of SPLITS) {
      const what = `${size} ${voices.join('')}`;
      const { boxes, panels, voices: rooms, timeTop, unit, width, lanes } = of(voices, size);
      const [top, bottom] = panels!;
      const first = boxes.filter((_, i) => voices[i] === 0), second = boxes.filter((_, i) => voices[i] === 1);
      const gap = 0.45 * unit;
      near(top!.y, 0.45 * unit, what);
      // Each block hangs on its own words
      near(Math.min(...first.map(box => box.y)), bottomOf(top!) + gap, what);
      near(Math.max(...second.map(bottomOf)), bottom!.y - gap, what);
      // What is left over is between the blocks
      assert.ok(Math.min(...second.map(box => box.y)) - Math.max(...first.map(bottomOf)) >= 1.2 * unit - 0.01, what);
      assert.ok(bottomOf(bottom!) < timeTop, what);
      for (const box of boxes) near(box.height, boxes[0]!.height, what);
      assert.ok(boxes.every(box => box.x >= 0 && box.x + box.width <= width + 0.01), what);
      assert.ok(boxes.every((a, i) => boxes.every((b, k) => i >= k || a.x + a.width <= b.x + 0.01 || b.x + b.width <= a.x + 0.01 || bottomOf(a) <= b.y + 0.01 || bottomOf(b) <= a.y + 0.01)), what);
      assert.ok(lanes.every(lane => lane.height > 0 && lane.width > 0), what);
      rooms.forEach((room, i) => near(room.y, panels![i]!.y, what));
    }
  });
  test('the bar, the line and the next one are inside their panel', () => {
    for (const voices of SPLITS) {
      const layout = of(voices);
      for (const room of layout.voices) assert.ok(lineTop(layout, room) + layout.lineSize * 1.15 + layout.nextSize * 1.21 <= bottomOf(room) + 0.01, voices.join(''));
    }
  });
  test('at most four rows; up to four singers every lane is as wide as the screen, 3 and 1 as 2 and 2', () => {
    for (const voices of SPLITS) {
      const { boxes, lyrics } = of(voices);
      assert.ok(new Set(boxes.map(box => box.y)).size <= 4, voices.join(''));
      if (voices.length <= 4) assert.ok(boxes.every(box => box.width === lyrics.width), voices.join(''));
    }
    near(of(split(3, 1)).boxes[0]!.height, of(split(2, 2)).boxes[0]!.height, '3+1');
  });
  test('the drawing uses this plan only when both voices are sung', () => {
    const sorted = (at: number[]) => [...at].sort((a, b) => a - b);
    const plain = (voices: number[]) => sorted(drawn(voices).painted.filter(p => p.call === 'fill').flatMap(p => p.rects).filter(([x]) => x === of([0, 1]).panels![0]!.x).map(([, y]) => y!));
    assert.ok(plain([0, 1]).includes(of([0, 1]).panels![0]!.y));
    for (const voices of [[0, 0], [1, 1, 1]]) {
      const { boxes, lyrics } = gameLayout(1920, 1080, voices.length);
      assert.deepEqual(plain(voices), sorted([...boxes, lyrics].map(rect => rect.y)), `${voices}`);
    }
  });
});

describe('the words', () => {
  test('the first voice\'s at the top, the second\'s at the bottom, each with its name and its singer\'s colour', () => {
    const ctx = drawn([1, 0]);
    const [top, bottom] = of([1, 0]).panels!;
    for (const [text, box, name] of [['first', top!, '▴ Mara'], ['second', bottom!, '▾ Joe']] as const) {
      assert.ok(yOf(ctx, text).every(y => y > box.y && y < bottomOf(box)), text);
      const label = ctx.text(name).find(p => Number(p.args[2]) > box.y && Number(p.args[2]) < bottomOf(box));
      assert.ok(label, name);
    }
    assert.deepEqual([lyric(ctx, 'first')[1]!.color, lyric(ctx, 'second')[1]!.color], [ink('red'), ink('blue')]);
  });
  test('two singers of a voice: its words fill in a colour that is nobody\'s', () => {
    const ctx = drawn([0, 0, 1]);
    assert.deepEqual([lyric(ctx, 'first')[1]!.color, lyric(ctx, 'second')[1]!.color], [CREAM, ink('green')]);
  });
  test('the same words: at both places, each in its colour, and the labels say so', () => {
    const same = [duet[0]!, { ...duet[0]!, player: 1 }];
    const ctx = drawn([0, 1], { tracks: same });
    const sung = lyric(ctx, 'first');
    assert.equal(sung.length, 4);
    assert.deepEqual([sung[1]!.color, sung[3]!.color], [ink('blue'), ink('red')]);
    assert.ok(ctx.texts().includes('▴ Mara · together') && ctx.texts().includes('▾ Joe · together'));
    assert.ok(!drawn([0, 1]).texts().some(text => text.includes('together')));
  });
  test('a long name of a part keeps "together" whole', () => {
    const same = [duet[0]!, { ...duet[0]!, player: 1 }];
    const ctx = drawn([0, 0, 0, 0, 1, 1, 1, 1], { tracks: same, names: ['Mara Quill-Montgomery of the Faraway Hills and the Valleys below them', 'Joe'] as never });
    assert.ok(ctx.texts().some(text => text.startsWith('▴ Mara') && text.endsWith(' · together')));
  });
  test('nothing moves when the other voice begins, rests or ends', () => {
    const tracks = [words([0, 'long'], [20, 'longer']), words([20, 'late'])];
    const at = (sec: number) => drawn([0, 1], { sec, tracks });
    assert.equal(yOf(at(0.5), 'long')[0], yOf(at(2.5), 'longer')[0]);
    assert.equal(yOf(at(2.5), 'late')[0], yOf(at(0.5), 'late')[0]);
  });
  test('a voice that rests longer than a few seconds says when it goes on, at the speed of the song', () => {
    // The first voice: 0 to 1 s, then from 30 s. The second sings all the time.
    const tracks = [words([0, 'first'], [300, 'back']), words(...Array.from({ length: 30 }, (_, i): [number, string] => [i * 12, 'on']))];
    const at = (sec: number, speed = 1) => drawn([0, 1], { sec, tracks, speed }).texts();
    assert.ok(at(11).includes('goes on in 19 s'));
    assert.ok(at(11, 2).includes('goes on in 10 s'));
    assert.ok(!at(11).includes('back'));
    // Three seconds before, the line shows with its count-down
    assert.ok(at(28).includes('back') && !at(28).some(text => text.startsWith('goes on')));
    const short = [words([0, 'first'], [60, 'back']), tracks[1]!];
    assert.ok(!drawn([0, 1], { sec: 1.5, tracks: short }).texts().some(text => text.startsWith('goes on')));
  });
  test('a voice that is done says nothing; before its first line that line shows', () => {
    const tracks = [words([0, 'first']), words([200, 'late'])];
    const ctx = drawn([0, 1], { sec: 5, tracks });
    assert.equal(lyric(ctx, 'first').length, 0);
    assert.ok(!ctx.texts().some(text => text.startsWith('goes on') || text.includes('together')));
    assert.equal(lyric(ctx, 'late').length, 1);
  });
  test('when a voice goes on', () => {
    const voice = words([0, 'a'], [100, 'b'], [130, 'c']);
    assert.equal(goesOnAt(voice, 5, 30, 60), null, 'sings');
    assert.equal(goesOnAt(voice, 20, 30, 60), 100);
    assert.equal(goesOnAt(voice, 70, 30, 60), null, 'soon');
    assert.equal(goesOnAt(voice, 115, 30, 60), null, 'a short rest');
    assert.equal(goesOnAt(voice, 500, 30, 60), null, 'done');
    assert.equal(goesOnAt(words([200, 'a']), 5, 30, 60), null, 'has not sung yet');
    assert.deepEqual([isOver(voice, 139), isOver(voice, 140)], [false, true]);
  });
  test('over a video each has its dark ground', () => {
    const grounds = drawn([0, 1]).painted.filter(p => p.call === 'fill' && p.color === 'rgba(0, 0, 0, 0.72)').map(p => p.rects[0]![1]);
    for (const panel of of([0, 1]).panels!) assert.ok(grounds.includes(panel.y));
  });
});

describe('the label and the words', () => {
  // Inter's glyphs from the baseline, in text sizes: the highest are accented capitals, the lowest brackets
  const UP = 1, DOWN = 0.235;
  const TEXT = 'ÅŻ and every single window on the avenue was lit up for the both of us to-night (jy)';
  const NAMES = ['Mara Quill-Montgomery of the Faraway Hills', 'Joe Tandy and the Valley Choir of the Lower Town'] as never;
  const long = () => track(line(note(0, 10, 0, TEXT)), line(note(20, 10, 0, 'Ęgjpqy')));
  const px = (font: string) => Number(/([\d.]+)px/.exec(font)![1]);

  test('no label and no badge comes near the letters of the line, whoever sings it, on a large screen and a small one', () => {
    for (const [width, height] of [[1920, 1080], [1280, 720]] as const) for (const voices of SPLITS) {
      const what = `${width}×${height} ${voices.join('')}`;
      // 4 px of 1920×1080
      const clear = (4 * height) / 1080;
      const tracks = [long(), { ...long(), player: 1 }];
      const lanes = singers(voices, { phone: true }).map(info => ({ ...info, voiceName: NAMES[info.voice]! }));
      const screen = screenAfter(songOf(tracks, lanes), stageOf('Playing'), tickAt(0.5, { running: false }));
      const ctx = frame(screen, 0.5, { width, height, t: key => (key === 'display.together' ? 'together' : key) });
      const { panels, lineSize, nextSize } = of(voices, [width, height]);
      for (const panel of panels!) {
        const inside = (y: number) => y > panel.y && y < bottomOf(panel);
        const written = ctx.painted.filter(p => p.call === 'fillText' && inside(Number(p.args[2])));
        const size = (p: (typeof written)[number]) => px(p.font);
        const lines = written.filter(p => p.args[0] === TEXT), labels = written.filter(p => /^[▴▾]/.test(`${p.args[0]}`));
        const badges = ctx.painted.filter(p => p.call === 'fill' || p.call === 'stroke').flatMap(p => p.rects)
          .filter(([, y, wide, high]) => wide! < panel.width / 2 && inside(y! + high! / 2));
        assert.ok(lines.length && labels.length && badges.length >= voices.length / 8, what);
        assert.ok(labels.every(p => `${p.args[0]}`.endsWith('together')), what);
        const letters = Math.min(...lines.map(p => Number(p.args[2]) - UP * size(p)));
        const lowest = Math.max(...labels.map(p => Number(p.args[2]) + DOWN * size(p)), ...badges.map(([, y, , high]) => y! + high!));
        assert.ok(letters - lowest >= clear, `${what}: ${(letters - lowest).toFixed(1)} px`);
        // The words keep their size, and the next line stays in the box
        assert.ok(lines.every(p => size(p) <= lineSize) && Math.min(lineSize, nextSize) > 0, what);
        const next = written.filter(p => p.args[0] === 'Ęgjpqy');
        assert.ok(next.length === 1 && Number(next[0]!.args[2]) + DOWN * size(next[0]!) <= bottomOf(panel), what);
      }
    }
  });
  test('the words boxes are as high as the drawing has them', () => {
    assert.deepEqual([of([0, 1]), of([0, 0, 0, 1])].map(l => Math.round(l.panels![0]!.height)), [175, 149]);
    assert.deepEqual([of([0, 1]), of([0, 0, 0, 1])].map(l => Math.round(l.lineSize)), [66, 56]);
  });
});

describe('the result', () => {
  test('up to four: the first voice\'s cards are first, each voice in the order of its microphones', () => {
    const voices = [1, 0, 1, 0];
    const score: ScoreMessage = {
      type: 'score', atCoreSec: 0, stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true, tonight: [], graph: { startSec: 0, endSec: 60, atSec: [0, 30, 60], skipped: [] },
      rows: voices.map((voice, i) => ({ playerId: i + 1, name: `Singer ${i + 1}`, micName: '', color: COLORS[i]!, mark: 'plain', voice, score: 1000, possibleScore: 9000, place: 1, difficulty: 'Medium', points: [0, 500, 1000] })),
    };
    const ctx = frame(screenAfter(songOf(duet, singers(voices)), score, stageOf('Score')), 60);
    // Reading order: rows from the top, each from the left
    const at = (i: number) => { const [, x, y] = ctx.text(`Singer ${i}`)[0]!.args as [string, number, number]; return Math.round(y) * 10000 + x; };
    const inOrder = [2, 4, 1, 3].map(at);
    assert.deepEqual(inOrder, [...inOrder].sort((a, b) => a - b));
  });
});
