import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { addFlag, markRange, scrollRange, setDoubts, setEnd, setLoop, setSong, setStart, toggleLoop } from '@uk/editor-model';
import {
  DEFAULT_THEME, barBeat, barMarks, barPartAt, barPlace, barWindow, dragBar, drawBarMarks, drawBarWindow, middleBeat, scrollToBar, showWhole, visibleBeats, zoomTo,
} from '../src/index.ts';
import type { Viewport } from '../src/index.ts';
import { FakeContext, open, stageOf } from './helpers.ts';

// The bar goes from beat -22 to 378
const song = open([': 18 4 60 a_', ': 23 5 60 b_', '- 58', ': 178 20 60 c_', ': 188 20 60 d_'], {
  audio_duration: 19.9, cleanup_segments: [{ start_ms: 3900, end_ms: 4900 }],
});
const range = scrollRange(song);
const { view } = stageOf(song);

describe('the window', () => {
  // 1000 pixels for 400 beats; beats 0 to 100 are seen
  const WIDTH = 1000;
  const seen = (from: Viewport) => {
    const { from: left, to } = visibleBeats(from);
    return [left, to].map(beat => Math.round(beat * 10) / 10);
  };

  test('is what is on the screen', () => {
    assert.deepEqual([range, barWindow(view, range, WIDTH)], [{ from: -22, to: 378 }, { from: 55, to: 305 }]);
    assert.deepEqual(barWindow(showWhole(view, range), range, WIDTH), { from: 0, to: 1000 });
  });

  test('close up it stays wide enough to hold, also at both ends of the song', () => {
    const close = zoomTo(view, 100, range);
    for (const scrollX of [-2200, 5000, 36_800]) {
      const { from, to } = barWindow({ ...close, scrollX }, range, WIDTH);
      assert.ok(Math.abs(to - from - 25) < 1e-6 && from >= 0 && to <= WIDTH, `${from} ${to}`);
      const narrow = barWindow({ ...close, scrollX }, range, 300);
      assert.ok(Math.abs(narrow.to - narrow.from - 16) < 1e-6 && narrow.from >= 0 && narrow.to <= 300);
      assert.equal(barPartAt(narrow, (narrow.from + narrow.to) / 2), 'window', 'its middle can be held');
    }
  });

  test('what is where', () => {
    const window = barWindow(view, range, WIDTH);
    assert.deepEqual([48, 49, 61, 62, 298, 299, 311, 312].map(x => barPartAt(window, x)),
      ['outside', 'left', 'left', 'window', 'window', 'right', 'right', 'outside']);
  });

  test('dragged it moves, as far as the song goes', () => {
    assert.deepEqual([0.25, 2, -2].map(by => seen(dragBar(view, 'window', by, range))), [[100, 200], [278, 378], [-22, 78]]);
    assert.equal(dragBar(view, 'window', 0.25, range).zoom, view.zoom);
  });

  test('an edge dragged zooms, and the other one stays', () => {
    assert.deepEqual(seen(dragBar(view, 'right', 0.25, range)), [0, 200]);
    assert.deepEqual(seen(dragBar(view, 'right', -0.125, range)), [0, 50]);
    assert.deepEqual(seen(dragBar(view, 'left', 0.125, range)), [50, 100]);
    assert.deepEqual(seen(dragBar(view, 'left', -1, range)), [-22, 100]);
    assert.deepEqual(seen(dragBar(view, 'right', 1, range)), [0, 378]);
  });

  test('past the other edge it ends at the closest zoom', () => {
    assert.deepEqual(seen(dragBar(view, 'right', -1, range)), [0, 10]);
    assert.deepEqual(seen(dragBar(view, 'left', 1, range)), [90, 100]);
  });
});

test('a press on the bar brings that place to the middle, as far as the song goes', () => {
  assert.equal(middleBeat(scrollToBar(view, 0.5, range)), 178);
  assert.deepEqual([0, 1].map(place => middleBeat(scrollToBar(view, place, range))), [28, 328]);
  assert.deepEqual([barPlace(178, range), barBeat(0.5, range), barBeat(7, range)], [0.5, 178, 378]);
});

test('what is marked on it', () => {
  const marks = barMarks(addFlag(setLoop(setEnd(setStart(song, 0.9), 14900), 78, 98), 138));
  assert.deepEqual(marks, {
    notes: [[0.1, 0.11], [0.1125, 0.125], [0.5, 0.55], [0.525, 0.575]].map(([from, to]) => ({ from, to, high: 0.5, singer: null })),
    breaks: [{ at: 0.2, singer: null }],
    cleanup: [{ from: 0.2, to: 0.25, recorded: false }],
    loop: { from: 0.25, to: 0.3 }, range: null, flags: [0.4], problems: [0.525], doubts: [],
    gap: 0.055, start: 0.05, end: 0.75,
  });
});

test('where the engine wasn\'t sure, but not what is about the whole song', () => {
  const draft = setSong(song, { draft: true });
  const { doubts } = barMarks(setDoubts(draft, [{ kind: 'unsung', startMs: 11_900, endMs: 13_900 }, { kind: 'lyrics', artist: 'a', title: 'b' }]));
  assert.deepEqual(doubts, [{ from: 0.6, to: 0.7 }]);
});

test('what I and O have marked, while it isn\'t looped', () => {
  const marked = markRange(song, 'in', 78);
  assert.deepEqual([barMarks(marked).range, barMarks(marked).loop], [{ from: 0.25, to: 1 }, null]);
  assert.deepEqual(barMarks(toggleLoop(marked, 0, { from: 0, to: 1 })).range, null);
});

test('the higher a note, the higher on the strip', () => {
  assert.deepEqual(barMarks(open([': 0 4 60 a', ': 4 4 72 b', ': 8 4 63 c'])).notes.map(n => n.high), [0, 1, 0.25]);
  assert.deepEqual(barMarks(open([])).notes, []);
});

test('a duet has each singer\'s notes, and only the active one\'s line breaks', () => {
  const duet = open(['P1', ': 0 4 60 a_', '- 10', ': 20 4 60 c_', 'P2', ': 5 4 60 b_', '- 12', ': 30 4 60 d_']);
  const { notes, breaks } = barMarks(duet);
  assert.deepEqual(notes.map(n => n.singer).sort(), [1, 1, 2, 2]);
  assert.deepEqual(breaks.map(b => b.singer), [1]);
});

describe('drawing it', () => {
  const size = { width: 1000, height: 40 };

  test('each singer\'s notes in their colour, higher ones higher; the range, and the loop in its own colour', () => {
    const duet = open(['P1', ': 0 10 60 a_', ': 100 10 72 b_', 'P2', ': 50 10 60 c_'], { audio_duration: 60 });
    const paint = (editor: typeof duet) => {
      const canvas = new FakeContext();
      drawBarMarks(canvas.context, size, barMarks(editor), null, DEFAULT_THEME);
      return canvas;
    };
    const [low, high] = paint(duet).in(DEFAULT_THEME.singers[1]).map(p => p.args as number[]);
    assert.ok(high![0]! > low![0]! && high![1]! < low![1]!);
    assert.equal(paint(duet).in(DEFAULT_THEME.singers[2]).length, 1);
    const looped = setLoop(duet, 20, 40);
    assert.equal(paint(looped).in(DEFAULT_THEME.loop.line).length, 1);
    assert.deepEqual([paint({ ...looped, loop: null }).in(DEFAULT_THEME.loop.line).length, paint({ ...looped, loop: null }).in(DEFAULT_THEME.loop.off).length], [0, 1]);
  });

  test('the window: darker beside it, and the playhead over all', () => {
    const canvas = new FakeContext();
    drawBarWindow(canvas.context, size, { from: 200, to: 300 }, 0.5, DEFAULT_THEME);
    assert.deepEqual(canvas.in(DEFAULT_THEME.strip.shade).map(p => p.args), [[0, 0, 200, 40], [300, 0, 700, 40]]);
    assert.equal(canvas.painted.at(-1)!.color, DEFAULT_THEME.playhead.line);
  });
});
