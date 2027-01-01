import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { chartProblems } from '@uk/chart';
import { addFlag, copy, pickDownbeat, setLoop, setStart, toggleAlign, togglePick } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { WORKSHOP_SIZES, cursorOf, cutAt, hitAt, lyricAt, menuTargetAt, notesBottom, tipAt, tracedPitchAt } from '../src/index.ts';
import type { Hit, PitchTrack, Playback, Stage } from '../src/index.ts';
import { open, paused, playing, select, stageOf, yOf } from './helpers.ts';

// Note 0: x 100–140, note 1: 140–180, a line break at 250, note 3: 300–320
const song = open([': 10 4 60 a', ': 14 4 62 b_', '- 25', ': 30 2 64 c_'], {
  audio_duration: 20, cleanup_segments: [{ start_ms: 3000, end_ms: 4000 }], // x 400–600
});
const stage = stageOf(song);

const name = (hit: Hit): string => [hit.on, 'part' in hit ? hit.part : 'edge' in hit ? hit.edge : '', 'note' in hit ? hit.note.id : '']
  .filter(part => part !== '').join(' ');
const hits = (from: Stage, points: [x: number, y: number][], playback: Playback = paused, adding = false) =>
  points.map(([x, y]) => name(hitAt(from, playback, { x, y }, adding)));
const on = (editor: EditorState) => stageOf(editor);

describe('what is under the pointer', () => {
  test('a note\'s body and its edges, five pixels wide', () => {
    const y = yOf(60);
    assert.deepEqual(hits(stage, [[99, y], [100, y], [104.9, y], [105, y], [135, y], [135.1, y], [120, y + 6.5], [120, y + 7]]),
      ['empty', 'note left 0', 'note left 0', 'note body 0', 'note body 0', 'note right 0', 'note body 0', 'empty']);
  });

  test('a short note can still be moved: its edges are a third of it at most', () => {
    const small = stageOf(song, { zoom: 4 }); // note 3: x 120–128
    assert.deepEqual(hits(small, [[121, yOf(64)], [124, yOf(64)], [127, yOf(64)]]), ['note left 3', 'note body 3', 'note right 3']);
  });

  test('the note drawn on top; in a duet only the active singer\'s', () => {
    const above = open([': 0 8 60 a', ': 4 8 60 b']);
    assert.deepEqual(hits(on(above), [[60, yOf(60)]]), ['note body 1']);
    const duet = open(['P1', ': 4 8 60 a', 'P2', ': 4 8 60 b']);
    assert.deepEqual(hits(on(duet), [[60, yOf(60)]]), ['note body 0']);
    assert.deepEqual(hits(on({ ...duet, activeSinger: 2 }), [[60, yOf(60)]]), ['note body 1']);
  });

  test('a line break, six pixels to both sides and at any height', () => {
    assert.deepEqual(hits(stage, [[244, 200], [256, 460], [257, 200]]), ['break', 'break', 'empty']);
  });

  test('in a group a note has no edges, with Ctrl neither', () => {
    assert.deepEqual(hits(on(select(song, 0, 1, 3)), [[101, yOf(60)]]), ['note body 0']);
    assert.deepEqual(hits(stage, [[101, yOf(60)]], paused, true), ['note body 0']);
  });

  test('where two selected notes touch, at the height of either', () => {
    const pair = on(select(song, 0, 1));
    assert.deepEqual(hits(pair, [[134, yOf(60)], [146, yOf(62)], [140, yOf(64)], [133, yOf(60)]]),
      ['boundary', 'boundary', 'empty', 'note body 0']);
    assert.deepEqual(hits(pair, [[138, yOf(60)]], paused, true), ['note body 0']);
  });

  test('the ends of the loop, before the notes and the ruler; a flag before the notes', () => {
    const marked = on(setLoop(addFlag(song, 12), 8, 60));
    assert.deepEqual(hits(marked, [[88, 480], [72, 10], [608, 300], [112, yOf(60)], [89, 480]]),
      ['loop start', 'loop start', 'loop end', 'flag', 'ruler']);
    assert.deepEqual(hits(marked, [[112, yOf(60)]], paused, true), ['note body 0']);
  });

  test('the playhead, ten pixels to both sides, but not at the song\'s start', () => {
    const here = { ...paused, playheadMs: 2500 }; // x 300
    assert.deepEqual(hits(stage, [[310, yOf(64)], [311, yOf(64)]], here), ['playhead', 'note body 3']);
    assert.deepEqual(hits(stageOf(song, { scrollX: -220 }), [[20, 200]], { ...paused, playheadMs: 0 }), ['empty']);
  });

  test('a cleanup range: its ends and its inside, only on the waveform', () => {
    assert.deepEqual(hits(stage, [[398, 40], [403, 40], [602, 40], [500, 74], [500, 75], [603, 40]]),
      ['cleanup start', 'cleanup range', 'cleanup end', 'cleanup range', 'empty', 'empty']);
    assert.deepEqual(hits(stageOf(song, { waveform: 0 }), [[500, 10]]), ['empty']);
  });

  test('the downbeat markers, while they are shown: with grid alignment, or the metronome and a downbeat', () => {
    const points: [number, number][] = [[328, 13], [329, 13], [320, 14], [0, 5], [640, 5]]; // a measure is 32 beats
    const none = ['empty', 'empty', 'empty', 'empty', 'empty'];
    assert.deepEqual(hits(stage, points), none);
    assert.deepEqual(hits(on(toggleAlign(song)), points), ['downbeat', 'empty', 'empty', 'downbeat', 'downbeat']);
    assert.deepEqual(hits(stage, points, { ...paused, metronome: true }), none);
    assert.deepEqual(hits(on(pickDownbeat(song, 0)), points, { ...paused, metronome: true }),
      ['downbeat', 'empty', 'empty', 'downbeat', 'downbeat']);
    assert.deepEqual(hits(on(toggleAlign(song)), [[500, 5], [500, 20]]), ['empty', 'cleanup range'], 'they lie over the waveform');
  });

  test('while the song plays only what leaves the notes alone', () => {
    const marked = on(setLoop(addFlag(song, 12), 70, 90));
    assert.deepEqual(hits(marked, [[120, yOf(60)], [250, 200], [112, 200], [960, 200], [700, 200], [100, 480], [500, 40]], playing),
      ['empty', 'empty', 'empty', 'empty', 'loop start', 'ruler', 'cleanup range']);
  });
});

describe('the cursor', () => {
  const at = (from: Stage, x: number, y: number, playback = paused) => cursorOf({ ...from, pointer: { x, y } }, playback);

  test('says what a press would do', () => {
    const y = yOf(60);
    assert.deepEqual([at(stage, 120, y), at(stage, 101, y), at(stage, 250, 200), at(stage, 50, 200), at(stage, 50, 480)],
      ['move', 'col-resize', 'col-resize', 'default', 'default']);
    assert.equal(at(on(select(song, 0, 1)), 140, y), 'ew-resize');
    assert.equal(at(on(toggleAlign(song)), 320, 5), 'ew-resize');
    assert.deepEqual([at(stage, 500, 40), at(stage, 400, 40)], ['move', 'col-resize']);
    assert.equal(at(stage, 120, y, playing), 'default');
    assert.equal(cursorOf(stage, paused), 'default');
  });

  test('a recorded range can\'t be moved', () => {
    const recorded = open([], { cleanup_segments: [{ start_ms: 3000, end_ms: 4000, patched: true }] });
    assert.equal(at(on(recorded), 500, 40), 'default');
  });

  test('a cross while something is picked or pasted, or no entry', () => {
    const start = on(togglePick(song, 'start'));
    assert.deepEqual([at(start, 90, 200), at(start, 110, 200)], ['crosshair', 'not-allowed']);
    const gap = stageOf(togglePick(song, 'gap'), { scrollX: -220 });
    assert.deepEqual([at(gap, 21, 200), at(gap, 9, 200)], ['crosshair', 'not-allowed']);
    assert.equal(at(on(copy(select(song, 0))), 120, yOf(60)), 'crosshair');
  });
});

describe('the tooltip', () => {
  const wrong = open([': 0 8 60 a', ': 4 8 60 b_', ': 20 4 62 _']);
  const { list } = chartProblems(wrong.chart.notes);
  const tip = (x: number, y: number) => {
    const found = tipAt({ ...on(wrong), pointer: { x, y } }, list);
    return found && [found.note.id, found.problems, found.joined];
  };

  test('why a note is red, and what its red dot means', () => {
    assert.deepEqual(tip(20, yOf(60)), [0, ['overlap'], false]);
    assert.deepEqual(tip(60, yOf(60)), [1, ['overlap'], false], 'the one on top');
    assert.deepEqual(tip(210, yOf(62)), [2, ['empty'], false]);
    assert.equal(tip(300, 200), null);
    assert.deepEqual(tipAt({ ...stage, pointer: { x: 136, y: yOf(60) - 2 } }, [])?.joined, true);
    assert.equal(tipAt({ ...stage, pointer: { x: 120, y: yOf(60) } }, []), null);
  });

  test('what the engine wasn\'t sure about, apart from what is wrong', () => {
    const doubt = { kind: 'unsure', line: 1, startMs: 0 } as const;
    const found = tipAt({ ...on(wrong), pointer: { x: 20, y: yOf(60) } }, [{ kind: 'unsure', beat: 0, endBeat: 12, ids: [0, 1], doubt }]);
    assert.deepEqual([found?.problems, found?.doubts], [[], [doubt]]);
  });
});

describe('the vocal trace', () => {
  const trace: PitchTrack = { // beats 10, 11, 12, 20, 21
    timesMs: [1500, 1550, 1600, 2000, 2050], pitches: [60.2, 59.9, 60.4, 65.8, 66.1], stepMs: 50,
  };

  test('what is sung on a note can be heard, not what is sung between them', () => {
    assert.equal(tracedPitchAt(stage, trace, { x: 112, y: yOf(60) - 10 }), 60);
    assert.equal(tracedPitchAt(stage, trace, { x: 112, y: yOf(63) }), null);
    assert.equal(tracedPitchAt(stage, trace, { x: 205, y: yOf(66) }), null);
  });

  test('the menu offers the note of the whole stretch', () => {
    const target = menuTargetAt(stage, { x: 206, y: yOf(66) }, trace);
    assert.deepEqual(target, { on: 'empty', beat: 21, pitch: 66, traced: { beat: 20, pitch: 66, duration: 1 } });
    assert.deepEqual(menuTargetAt(stage, { x: 206, y: yOf(66) }), { on: 'empty', beat: 21, pitch: 66, traced: null });
  });
});

describe('what a menu is for', () => {
  const target = (editor: EditorState, x: number, y: number, view = {}) => menuTargetAt(stageOf(editor, view), { x, y });

  test('a note (before a flag), a line break, a flag, an empty place', () => {
    const marked = addFlag(addFlag(setStart(song, 1), 12), 70);
    const flag = marked.flags[1]!;
    assert.deepEqual(target(marked, 117, yOf(60)), { on: 'note', id: 0, beat: 11.7 });
    assert.deepEqual(target(marked, 252, 200), { on: 'break', id: 2, beat: 25.2 });
    assert.deepEqual(target(marked, 705, 200), { on: 'flag', id: flag.id, beat: 70 });
    assert.deepEqual(target(marked, 804, yOf(61)), { on: 'empty', beat: 80, pitch: 61, traced: null });
  });

  test('the waveform and its ranges, with the moment', () => {
    assert.deepEqual(target(song, 500, 40), { on: 'cleanup', id: song.chart.cleanup[0]!.id, ms: 3500 });
    assert.deepEqual(target(song, 800, 40), { on: 'waveform', ms: 5000 });
    assert.equal(target(song, 800, 40, { waveform: 0 }).on, 'empty');
  });

  test('while notes are waiting to be pasted only that', () => {
    assert.deepEqual(target(copy(select(song, 0)), 117, yOf(60)), { on: 'paste', beat: 12 });
  });
});

test('what the blade cuts, and what a double click writes', () => {
  const cut = (x: number, y: number, playback = paused) => cutAt(stage, playback, { x, y });
  assert.deepEqual(cut(124, yOf(60)), { id: 0, beat: 12 });
  assert.deepEqual([cut(103, yOf(60)), cut(137, yOf(60)), cut(50, 200), cut(124, yOf(60), playing)], [null, null, null, null]);
  const blade = { ...stage, blade: true };
  assert.deepEqual([cursorOf({ ...blade, pointer: { x: 124, y: yOf(60) } }, paused), cursorOf({ ...blade, pointer: { x: 50, y: 200 } }, paused)], ['crosshair', 'default']);

  assert.deepEqual([lyricAt(stage, paused, { x: 124, y: yOf(60) }), lyricAt(stage, paused, { x: 50, y: 200 })], [0, null]);
  assert.deepEqual([lyricAt(stage, playing, { x: 124, y: yOf(60) }), lyricAt(blade, paused, { x: 124, y: yOf(60) })], [null, null]);
  const workshop = stageOf(song, { sizes: WORKSHOP_SIZES });
  const strip = notesBottom(workshop.view) + 5;
  assert.deepEqual([lyricAt(workshop, paused, { x: 150, y: strip }), lyricAt(workshop, paused, { x: 250, y: strip })], [1, null]);
  const duet = open(['P1', ': 10 4 60 a', 'P2', ': 10 4 72 b']);
  assert.equal(lyricAt(stageOf(duet, { sizes: WORKSHOP_SIZES }), paused, { x: 120, y: strip }), 0, 'of the singer who is edited');
});
