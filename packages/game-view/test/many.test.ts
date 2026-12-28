/** Five to eight singers. Up to four are tested where they always were. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { widest } from '../src/draw-stages.ts';
import type { LaneInfo, ScoreMessage } from '../src/index.ts';
import { pairsResult, placesOf } from '../src/draw-result.ts';
import { gameLayout, pairsLayout } from '../src/layout.ts';
import type { GameLayout, Rect } from '../src/layout.ts';
import { rowPlan } from '../src/rows.ts';
import { aheadOfMiddle, farthest } from '../src/score.ts';
import { DEFAULT_THEME } from '../src/theme.ts';
import { frame, laneOf, line, note, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

const COLORS = ['blue', 'red', 'green', 'yellow', 'purple', 'orange', 'teal', 'white'] as const;
const singers = (voices: readonly number[], rest: Partial<LaneInfo> = {}) => voices.map((voice, i) => laneOf(i + 1, voice, 0, { color: COLORS[i]!, ...rest }));
const solo = (count: number) => Array.from({ length: count }, () => 0);
const of = (voices: readonly number[], [width, height]: readonly [number, number] = [1920, 1080]) => pairsLayout(width, height, rowPlan(voices), new Set(voices).size);
const overlap = (a: Rect, b: Rect) => a.x < b.x + b.width - 0.01 && b.x < a.x + a.width - 0.01 && a.y < b.y + b.height - 0.01 && b.y < a.y + a.height - 0.01;
const round = (...values: number[]) => values.map(Math.round);

describe('where things are', () => {
  test('the sizes of the drawing', () => {
    const sizes = (l: GameLayout) => [...round(l.boxes[0]!.height, l.boxes[0]!.width, l.barHeight), Number(l.rowHeight.toFixed(1)), ...round(l.labelSize, l.pointsSize, l.lineSize, l.nextSize)];
    assert.deepEqual(sizes(of(solo(5))), [258, 879, 28, 15.6, 31, 38, 66, 38]);
    assert.deepEqual(sizes(of(solo(8))), [190, 879, 19, 9.9, 31, 38, 66, 38]);
    assert.deepEqual(sizes(of([0, 0, 0, 1, 1])), [220, 879, 24, 12.5, 31, 38, 56, 33]);
    assert.deepEqual(sizes(of([0, 0, 0, 0, 1, 1, 1, 1])), [162, 879, 15, 7.6, 31, 38, 56, 33]);
    assert.equal(Math.round(of(solo(7)).boxes[6]!.width), 1785);
  });
  test('nothing lies on anything else, on any screen, whoever sings what', () => {
    for (const size of [[1920, 1080], [3840, 2160], [1280, 720], [1024, 768], [2560, 1080]] as const)
      for (let count = 5; count <= 8; count++) for (let bits = 0; bits < 2 ** count; bits++) {
        const { boxes, lanes, lyrics, timeTop } = of(Array.from({ length: count }, (_, i) => (bits >> i) & 1), size);
        const all = [...boxes, lyrics];
        assert.ok(all.every((a, i) => all.every((b, k) => i >= k || !overlap(a, b))), `${size} ${count} ${bits}`);
        assert.ok(all.every(box => box.x >= 0 && box.x + box.width <= size[0]! && box.y + box.height <= timeTop), `${size} ${count} ${bits}`);
        assert.ok(lanes.every(lane => lane.height > 0 && lane.width > 0));
      }
  });
  test('a duet has a panel for each voice, both in the room of the words', () => {
    const { panels, voices, lyrics } = of([0, 1, 0, 1, 0]);
    assert.equal(panels!.length, 2);
    assert.ok(!overlap(panels![0]!, panels![1]!) && panels![0]!.y === lyrics.y);
    assert.ok(voices.every((room, i) => room.y > panels![i]!.y && room.y < panels![i]!.y + panels![i]!.height));
    assert.equal(of(solo(5)).panels, undefined);
    assert.equal(gameLayout(1920, 1080, 4, 2).panels, undefined);
  });
});

describe('the song', () => {
  const words = track(line(...['one ', 'two ', 'three ', 'four'].map((syllable, i) => note(i * 10, 10, 0, syllable))));
  const at = (sec: number, count = 5, gapMs = 0, voice = words) => frame(screenAfter(songOf([voice], singers(solo(count)), { gapMs }), stageOf('Playing'), tickAt(sec, { running: false })), sec);

  test('before the first word the names are large in the lanes, then the notes come', () => {
    assert.equal(at(1, 5, 5000).text('PLAYER 3').length, 2);
    assert.equal(at(4, 5, 5000).text('PLAYER 3').length, 1);
    assert.equal(at(1, 4, 5000).text('PLAYER 3').length, 1);
  });
  test('syllables of a line: all in a lane, or none', () => {
    const many = track(line(...Array.from({ length: 16 }, (_, i) => note(i * 4, i === 15 ? 30 : 3, 0, 'word '))));
    assert.equal(at(1).texts().filter(text => text === 'two').length, 5 * 2);
    // Only the last bar of the halves would have room for its own; the full lane has room for all
    const texts = at(1, 5, 0, many).texts().filter(text => text === 'word');
    assert.equal(texts.length % 32, 0);
  });
  test('names in dark colours are written lighter', () => {
    const [name] = at(1).text('PLAYER 5');
    assert.equal(name!.color, DEFAULT_THEME.names!.purple);
  });
  test('the first voice is the upper one, also when somebody else is first; who is away has a filled sign', () => {
    const [a, b] = [track(line(note(0, 20, 0, 'upper'))), track(line(note(0, 20, 0, 'lower')))];
    const drawn = (voices: number[], names: [string | null, string | null] = ['Mara Quill', 'Joe']) => {
      const lanes = singers(voices).map(lane => ({ ...lane, voiceName: names[lane.voice]! }));
      return frame(screenAfter(songOf([a, b], lanes), stageOf('Playing'), tickAt(1, { running: false })), 1, { t: key => (key === 'book.voice' ? 'Voice {0}' : key) });
    };
    const ctx = drawn([1, 0, 0, 1, 0]);
    const top = (text: string) => ctx.text(text).map(p => Number(p.args[2]));
    assert.ok(Math.min(...top('upper')) < Math.min(...top('lower')));
    assert.equal(ctx.text('▴ Mara Quill').length, 3 + 1);
    assert.equal(ctx.text('▾ Joe').length, 2 + 1);
    const filled = (c: typeof ctx) => c.in('#ffd9a0').filter(p => p.call === 'fill').length;
    assert.equal(filled(ctx), 0);
    assert.equal(filled(drawn([0, 0, 0, 0, 0, 1, 1, 1])), 1);
    assert.ok(drawn([0, 1, 0, 1, 0], [null, null]).texts().includes('▾ Voice 2'));
  });
  test('a long name stays whole, the name of the part gets shorter', () => {
    const lanes = singers([0, 0, 0, 1, 1], { name: 'Maksymilian Aleksander', voiceName: 'Mara Quill-Montgomery of the Hills' });
    const texts = frame(screenAfter(songOf([words, words], lanes), stageOf('Playing'), tickAt(1, { running: false })), 1).texts();
    assert.equal(texts.filter(text => text === 'MAKSYMILIAN ALEKSANDER').length, 5);
    assert.ok(texts.includes('▴ Mara'));
  });
});

describe('the result', () => {
  const score = (voices: (number | null)[]): ScoreMessage => ({
    type: 'score', atCoreSec: 0, stoppedAtSec: null, skippedNotes: false, speed: 1, countsAsPlay: true, graph: { startSec: 0, endSec: 60, atSec: [0, 30, 60], skipped: [] },
    tonight: [{ name: 'Ola', color: 'blue', mark: 'plain', score: 2 }],
    rows: voices.map((voice, i) => ({ playerId: i + 1, name: `Singer ${i + 1}`, micName: '', color: COLORS[i]!, mark: 'plain', voice, score: 1000 * (i + 1), possibleScore: 9000, place: voices.length - i > 3 ? 0 : voices.length - i, difficulty: 'Medium', points: [0, 500 * i, 1000 * (i + 1)] })),
  });
  const drawn = (voices: (number | null)[]) => frame(screenAfter(songOf([track(line(note(0, 20)))]), score(voices), stageOf('Score')), 60).texts();

  test('cards stand in the rows of the lanes, the graph below them', () => {
    const all = { x: 82, y: 126, width: 1756, height: 804 };
    for (const voices of [solo(5), [0, 1, 1, 1, 1, 1], solo(7), [0, 0, 0, 0, 0, 1, 1, 1]]) {
      const { cards, graph } = pairsResult(voices.map(voice => ({ voice })), all), plan = rowPlan(voices);
      cards.forEach((card, i) => assert.equal(card.width === all.width, plan.places[i]!.side === 'full'));
      assert.ok(cards.every((card, i) => card.y + card.height < graph.y && cards.every((other, k) => i >= k || !overlap(card, other))));
      assert.ok(graph.height > 350 && Math.round(graph.y + graph.height) === 930);
    }
  });
  test('from five on: ahead and behind, and no ranking of the evening', () => {
    assert.ok(drawn(solo(4)).includes('<result.graph>') && drawn(solo(4)).includes('<RESULT.TONIGHT>'));
    const five = drawn(solo(5).map(() => null));
    assert.ok(five.includes('<result.graph_ahead>') && five.includes('<result.middle>') && five.includes('+2\u202f000') && five.includes('−2\u202f000'));
    assert.ok(!five.includes('<RESULT.TONIGHT>') && !five.includes('<result.graph>'));
  });
  test('all have a place, though the core gives only three; nobody without points has one', () => {
    assert.deepEqual(placesOf([6600, 3200, 3200, 3200, 2500, 0]), [1, 2, 2, 2, 5, 0]);
    const eight = drawn(solo(8));
    assert.deepEqual(['1', '2', '3', '4', '5', '6', '7', '8'].filter(place => !eight.includes(place)), []);
    assert.ok(!eight.includes('–'));
    const message = score(solo(5));
    const silent = { ...message, rows: message.rows.map((row, i) => (i ? row : { ...row, score: 0 })) };
    assert.equal(frame(screenAfter(songOf([track(line(note(0, 20)))]), silent, stageOf('Score')), 60).texts().filter(text => text === '–').length, 1);
  });
  test('ahead of the middle of all', () => {
    assert.deepEqual(aheadOfMiddle([[0, 10], [0, 20], [0, 60]], 2), [[0, -20], [0, -10], [0, 30]]);
    assert.deepEqual([[[0]], [[-1400]], [[20100, -3]], [[99999]]].map(farthest), [100, 1500, 25000, 100000]);
  });
});

test('the names before the first song: only those too wide for the row give way', () => {
  assert.equal(widest([100, 100, 300, 100], 700), Infinity, 'all fit, so none is cut');
  assert.equal(widest([100, 400, 100, 300], 700), 250, 'the two long ones share what is left');
  assert.equal(widest([400, 400], 600), 300);
});
