import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  addCleanup, addFlag, insertBreak, moveNotes, scrollRange, setBpm, setGap, undo,
} from '@uk/editor-model';
import {
  beatToX, createViewport, follow, formatRuler, formatTime, isWhole, middleBeat, noteHeight, pitchName, pitchOf, pitchToY, rowHeight, rulerStep, scrollAtEdge,
  scrollBy, scrollTo, settle, showBeat, showPlayhead, showSelection, showSpan, showWhole, sliderOf, stepOf, visibleBeats, xToBeat, yToPitch, wholeZoom, zoomOfSlider, zoomTo,
} from '../src/index.ts';
import type { Viewport } from '../src/index.ts';
import { open, select, stageOf, yOf } from './helpers.ts';

const song = open([': 0 4 60 a', ': 4 4 64 b_', ': 100 4 62 c'], { audio_duration: 20 });
const { view } = stageOf(song);
const range = scrollRange(song); // -22 to 380

describe('places', () => {
  test('beats and x, pitches and y, there and back', () => {
    const scrolled = { ...view, scrollX: -35 };
    assert.deepEqual([beatToX(scrolled, 4), xToBeat(scrolled, 75), visibleBeats(scrolled)], [75, 4, { from: -3.5, to: 96.5 }]);
    assert.deepEqual([pitchToY(view, 60), yToPitch(view, yOf(60)), rowHeight(view)], [yOf(60), 60, 15]);
    assert.equal(Math.round(yToPitch(view, yOf(60) + 7)), 60);
    assert.equal(Math.round(yToPitch(view, yOf(60) + 8)), 59);
  });

  test('the waveform takes its height from the notes; a note is 9 to 16 pixels high', () => {
    assert.deepEqual(view.pitches, { min: 50, max: 74 });
    assert.equal(pitchToY({ ...view, waveform: 0 }, 74), 34);
    assert.deepEqual([200, 496, 2000].map(height => noteHeight({ ...view, height })), [9, 13, 16]);
  });

  test('what the pointer snaps to depends on the zoom', () => {
    assert.deepEqual([4, 3.9].map(zoom => stepOf(song, { ...view, zoom })), [1, 4]);
  });
});

describe('scrolling', () => {
  test('from the song\'s start to its end', () => {
    assert.deepEqual(range, { from: -22, to: 380 });
    assert.equal(createViewport(song, 1000, 496, { zoom: 10 }).scrollX, -220);
    assert.equal(scrollBy(view, -1000, range).scrollX, -220);
    assert.equal(scrollBy(view, 9999, range).scrollX, 2800);
    assert.equal(scrollTo(view, 0, range), view);
    assert.equal(scrollTo({ ...view, width: 9999 }, 500, range).scrollX, -220, 'a song shorter than the screen');
  });

  test('a beat is shown with a little around it', () => {
    assert.equal(showBeat(view, 50, range), view);
    assert.equal(beatToX(showBeat(view, 99, range), 99), 944);
    assert.equal(beatToX(showBeat({ ...view, scrollX: 500 }, 45, range), 45), 56);
  });

  test('at the edges while dragging: faster further out', () => {
    const by = (x: number) => scrollAtEdge({ ...view, scrollX: 1000 }, x, range).scrollX - 1000;
    assert.deepEqual([500, 0, 1000, -1, -40, -500, 1001, 1060, 1900].map(by), [0, 0, 0, -3, -28, -56, 3, 42, 56]);
  });
});

describe('zooming', () => {
  const middle = { ...view, scrollX: 1000 };

  test('what is under the pointer stays there', () => {
    for (const zoom of [5, 11, 80]) assert.equal(xToBeat(zoomTo(middle, zoom, range, 300), 300), 130);
  });

  test('without a pointer the middle stays', () => {
    for (const zoom of [8, 11, 80]) assert.equal(middleBeat(zoomTo(middle, zoom, range)), 150);
  });

  test('the whole song', () => {
    const whole = showWhole(middle, range);
    assert.deepEqual([visibleBeats(whole).from, Math.round(visibleBeats(whole).to)], [-22, 380]);
    assert.deepEqual([isWhole(whole, range), isWhole(middle, range)], [true, false]);
    assert.equal(follow(whole, 300, 'steady', range), whole, 'it stands still while the song plays');
  });

  test('a part over the whole width, with a little beside it', () => {
    const line = showSpan(view, { from: 100, to: 140 }, range);
    assert.deepEqual([beatToX(line, 100), beatToX(line, 140)].map(Math.round), [32, 968]);
    assert.equal(showSpan(view, { from: 100, to: 101 }, range).zoom, 100);
    assert.equal(isWhole(showSpan(view, { from: -22, to: 380 }, range), range), true);
  });

  test('the slider goes from the whole song to the closest, every step as much as the one before', () => {
    assert.deepEqual([0, 1].map(place => zoomOfSlider(view, place, range)), [wholeZoom(view, range), 100]);
    for (const place of [0, 0.3, 1]) {
      assert.ok(Math.abs(sliderOf({ ...view, zoom: zoomOfSlider(view, place, range) }, range) - place) < 1e-9);
    }
    const [a, b, c] = [0.2, 0.4, 0.6].map(place => zoomOfSlider(view, place, range));
    assert.ok(Math.abs(b! / a! - c! / b!) < 1e-9);
  });

  test('no further than the whole song, no closer than 100 pixels a beat', () => {
    assert.deepEqual([0, 999].map(zoom => zoomTo(middle, zoom, range).zoom), [1000 / 402, 100]);
    assert.equal(zoomTo(middle, 10, range), middle);
    assert.equal(zoomTo({ ...view, scrollX: -220 }, 5, range).scrollX, -110);
  });
});

describe('following the playhead', () => {
  const at = (beat: number, mode: 'page' | 'steady', from: Viewport = view, loop = { startBeat: 0, endBeat: 0 }) =>
    follow(from, beat, mode, range, loop.endBeat ? loop : null).scrollX;

  test('page by page: only when it leaves the screen', () => {
    assert.equal(follow(view, 99.9, 'page', range), view);
    assert.deepEqual([at(100, 'page'), at(250, 'page'), at(-5, 'page')], [1000, 2000, -220]);
  });

  test('steady: it stays at 30% of the width, also at the song\'s end', () => {
    assert.deepEqual([at(100, 'steady'), at(380, 'steady'), at(-22, 'steady')], [700, 3500, -220]);
  });

  test('inside the loop the view stays on the loop', () => {
    const loop = { startBeat: 90, endBeat: 200 };
    assert.deepEqual([at(91, 'steady', view, loop), at(199, 'steady', view, loop)], [900, 1000]);
    assert.equal(at(150, 'page', view, loop), 1000);
    assert.equal(at(150, 'steady', view, { startBeat: 140, endBeat: 160 }), 1400, 'a loop shorter than the screen');
    assert.equal(at(250, 'steady', view, loop), 2200);
  });

  test('a jump off the screen brings it to a tenth of the width', () => {
    assert.equal(showPlayhead(view, 50, range), view);
    assert.equal(beatToX(showPlayhead(view, 200, range), 200), 100);
  });
});

describe('after a command', () => {
  test('the pitches of the notes are shown', () => {
    const higher = moveNotes(select(song, 1), { pitch: 20 });
    assert.deepEqual(settle(view, song, higher).pitches, { min: 54, max: 90 });
    assert.equal(settle(view, song, addFlag(song, 5)), view);
  });

  test('a BPM or GAP change, and its undo, leave the same moment in the middle', () => {
    for (const changed of [setBpm(song, 600), setGap(song, 40)]) {
      const after = settle({ ...view, scrollX: 1000 }, song, changed);
      const moment = changed.chart.gapMs + middleBeat(after) * 15000 / changed.chart.bpm;
      assert.ok(Math.abs(moment - 8500) < 1e-6, `${moment}`);
      assert.equal(settle(after, changed, undo(changed)).scrollX, 1000);
    }
  });

  test('what the arrow keys move stays on the screen', () => {
    assert.equal(showSelection(view, select(song, 1)), view);
    assert.equal(middleBeat(showSelection(view, select(song, 2))), 100);
    assert.equal(beatToX(showSelection({ ...view, scrollX: 40 }, select(song, 2), 'right'), 104), 992);
    assert.equal(beatToX(showSelection(view, addFlag(song, 100)), 100), 944);
    assert.equal(beatToX(showSelection(view, insertBreak(song, 100)), 100), 944);
    const cleaned = addCleanup(song, 6000);
    const end = cleaned.chart.cleanup[0]!.endMs / 50 - 20;
    assert.ok(Math.abs(beatToX(showSelection({ ...view, scrollX: 10 * end }, cleaned, 'right'), end) - 12) < 1e-6);
    assert.equal(showSelection(view, song), view);
  });
});

describe('labels', () => {
  test('of the ruler', () => {
    assert.deepEqual([0, 61.5, 600, -0.25].map(formatTime), ['0:00.000', '1:01.500', '10:00.000', '-0:00.250']);
    assert.deepEqual([40, 10, 3, 1, 0.5, 0.2, 0.05].map(zoom => rulerStep(300, zoom)), [0.1, 0.5, 1, 5, 10, 30, 60]);
    assert.deepEqual([formatRuler(61.5, 0.5), formatRuler(61, 1)], ['1:01.5', '1:01']);
  });

  test('of a pitch', () => {
    assert.deepEqual([60, 61, 59, 0, -1].map(pitchName), ['C4', 'C#4', 'B3', 'C-1', 'B-2']);
    assert.deepEqual(['C4', ' c#4', 'Db4', 'h3', 'b3', 'bb3', 'C-1', '64', 'G9'].map(pitchOf), [60, 61, 61, 59, 59, 58, 0, 64, 127]);
    assert.deepEqual(['', 'C', 'K4', '4C', 'G#9', '128', '-3', '6.5'].map(pitchOf), Array(8).fill(null));
  });
});
