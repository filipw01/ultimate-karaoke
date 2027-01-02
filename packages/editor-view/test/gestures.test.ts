import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  markRange, addFlag, copy, cut, markSaved, pickDownbeat, selectCleanup, setLoop, setSongDuration, toggleAlign, togglePick, undo, unsaved,
} from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import {
  beatToX, cancelGesture, changeEditor, cursorOf, doubleClick, keyContext, openMenu, pointerDown, pointerLeave, pointerMove,
  pointerUp, pressOf, shownDownbeat, wheel,
} from '../src/index.ts';
import type { PitchTrack, Stage } from '../src/index.ts';
import { at, drag, open, paused, playing, select, selected, show, stageOf, steps, yOf } from './helpers.ts';

// Note 0: x 100–140, note 1: 140–180, a line break at 250, note 3: 300–340
const song = open([': 10 4 60 a', ': 14 4 62 b_', '- 25', ': 30 4 64 c_'], {
  audio_duration: 20, cleanup_segments: [{ start_ms: 3000, end_ms: 4000 }], // x 400–600
});
const stage = stageOf(song);
const on = (editor: EditorState) => stageOf(editor);
const notes = ({ editor }: Stage) => show(editor);
const before = show(song);

describe('a click', () => {
  test('on a note selects it and sounds its pitch while held', () => {
    const { stage: after, effects } = drag(stage, [[120, yOf(60)]]);
    assert.deepEqual([selected(after.editor), steps(after.editor), after.gesture], [[0], 0, null]);
    assert.deepEqual(effects, [{ do: 'tone', pitch: 60 }, { do: 'toneEnd' }]);
    assert.equal(after.view, stage.view);
  });

  test('into a group leaves only that note; up to three pixels of movement are still a click', () => {
    const group = on(select(song, 0, 1, 3));
    assert.deepEqual(selected(drag(group, [[120, yOf(60)], [123, yOf(60) + 3]]).stage.editor), [0]);
    assert.deepEqual(notes(drag(group, [[120, yOf(60)], [123, yOf(60) + 3]]).stage), before);
  });

  test('with Ctrl puts a note in and takes it out', () => {
    const both = drag(on(select(song, 0)), [[150, yOf(62)]], { mod: true }).stage;
    assert.deepEqual(selected(both.editor), [0, 1]);
    assert.deepEqual(selected(drag(both, [[120, yOf(60)]], { mod: true }).stage.editor), [1]);
  });

  test('on an empty place or with Alt anywhere moves the playhead; selected notes stay selected', () => {
    for (const [x, y, alt] of [[50, 200, false], [50, yOf(60), true], [120, yOf(60), true]] as const) {
      const { stage: after, effects } = drag(on(select(song, 1)), [[x, y]], { alt });
      assert.deepEqual(effects, [{ do: 'seek', ms: 1000 + x * 5 }]);
      assert.deepEqual([selected(after.editor), after.gesture], [[1], null]);
    }
  });

  test('the playhead stays inside the song', () => {
    const seek = (x: number, editor = song) => drag(stageOf(editor, { scrollX: -220 }), [[x, 200]]).effects[0];
    assert.deepEqual(seek(5), { do: 'seek', ms: 0 });
    assert.deepEqual(seek(900, setSongDuration(song, 4)), { do: 'seek', ms: 4000 });
    assert.deepEqual(seek(900, setSongDuration(song, 0)), { do: 'seek', ms: 4400 });
  });

  test('while the song plays only moves the playhead', () => {
    const { stage: after, effects } = drag(stage, [[120, yOf(60)], [200, yOf(60)]], {}, playing);
    assert.deepEqual([notes(after), selected(after.editor), effects], [before, 'none', [{ do: 'seek', ms: 1600 }]]);
  });

  test('on the vocal trace sounds its pitch', () => {
    const trace: PitchTrack = { timesMs: [1600], pitches: [61.1], stepMs: 25 };
    assert.deepEqual(drag(stage, [[120, yOf(61) - 3]], {}, paused, trace).effects, [{ do: 'tone', pitch: 61 }, { do: 'toneEnd' }]);
  });

  test('of another button does nothing', () => {
    const { stage: after, effects } = pointerDown(stage, paused, at(120, yOf(60), { button: 2 }));
    assert.deepEqual([after.gesture, after.editor, effects], [null, song, []]);
  });
});

describe('dragging notes', () => {
  test('by beats and semitones, as one undo step', () => {
    const { stage: after, effects } = drag(stage, [[120, yOf(60)], [126, yOf(60)], [144, yOf(61)], [145, yOf(63)]]);
    assert.equal(notes(after)[0], ': 13 4 63 a');
    assert.deepEqual([steps(after.editor), show(undo(after.editor))], [1, before]);
    assert.deepEqual(effects, [60, 61, 63].map(pitch => ({ do: 'tone', pitch }) as object).concat({ do: 'toneEnd' }));
  });

  test('back to where it was: nothing happened', () => {
    const { stage: after } = drag(stage, [[120, yOf(60)], [200, yOf(66)], [121, yOf(60)]]);
    assert.deepEqual([notes(after), steps(after.editor), unsaved(after.editor).chart], [before, 0, false]);
  });

  test('with Shift the pitch stays', () => {
    assert.equal(notes(drag(stage, [[120, yOf(60)], [140, yOf(66)]], { shift: true }).stage)[0], ': 12 4 60 a');
  });

  test('a group together, not higher than the note held can go on the screen', () => {
    const { stage: after, effects } = drag(on(select(song, 0, 1)), [[160, yOf(62)], [180, -500]]);
    assert.deepEqual(notes(after).slice(0, 2), [': 12 4 72 a', ': 16 4 74 b_']);
    assert.deepEqual(effects, [{ do: 'tone', pitch: 62 }, { do: 'toneEnd' }]);
  });

  test('the pitches shown stay the same while dragging and fit the notes after it', () => {
    const { during, stage: after } = drag(stage, [[320, yOf(64)], [320, yOf(74)]]);
    assert.deepEqual([during.view.pitches, after.view.pitches], [{ min: 50, max: 74 }, { min: 54, max: 80 }]);
  });

  test('beyond the edge the view scrolls and the note comes along, also when only that is repeated', () => {
    let { stage: now } = pointerDown(stage, paused, at(120, yOf(60)));
    for (let i = 0; i < 10; i++) now = pointerMove(now, at(1040, yOf(60))).stage;
    assert.equal(now.view.scrollX, 280);
    assert.equal(show(now.editor).at(-1), ': 130 4 60 a');
    assert.equal(steps(now.editor), 1);
  });
});

describe('dragging edges', () => {
  const after = (from: Stage, x: number, y: number, by: number) => notes(drag(from, [[x, y], [x + by, y]]).stage);

  test('of one note', () => {
    assert.equal(after(stage, 101, yOf(60), -22)[0], ': 8 6 60 a');
    assert.equal(after(stage, 339, yOf(64), 30)[3], ': 30 7 64 c_');
    assert.equal(after(stage, 339, yOf(64), -300)[3], ': 30 1 64 c_');
  });

  test('where two selected notes touch, both', () => {
    assert.deepEqual(after(on(select(song, 0, 1)), 141, yOf(60), 22).slice(0, 2), [': 10 6 60 a', ': 16 2 62 b_']);
  });
});

describe('dragging a line break, a flag, a cleanup range', () => {
  test('a line break', () => {
    const { stage: after } = drag(stage, [[252, 200], [282, 100]]);
    assert.deepEqual([notes(after)[2], selected(after.editor), steps(after.editor)], ['- 28', [2], 1]);
  });

  test('a flag; that is no undo step', () => {
    const { stage: after } = drag(on(addFlag(song, 50)), [[505, 200], [525, 200]]);
    assert.deepEqual([after.editor.flags[0]?.beat, selected(after.editor), steps(after.editor)], [52, 'flag', 0]);
  });

  test('a cleanup range and its ends', () => {
    const range = (x: number, by: number) => {
      const { startMs, endMs } = drag(stage, [[x, 40], [x + by, 40]]).stage.editor.chart.cleanup[0]!;
      return [startMs, endMs];
    };
    assert.deepEqual([range(500, 31), range(400, 10), range(600, -50)], [[3155, 4155], [3050, 4000], [3000, 3750]]);
  });

  test('the view goes along with the end of the range that is ahead', () => {
    const { stage: after } = drag(stage, [[500, 40], [900, 40]]);
    assert.equal(beatToX(after.view, (after.editor.chart.cleanup[0]!.endMs - 1000) / 50), 988);
  });

  test('a recorded range is only selected; a press elsewhere deselects it', () => {
    const recorded = open([], { cleanup_segments: [{ start_ms: 3000, end_ms: 4000, patched: true }] });
    const { stage: after } = drag(on(recorded), [[500, 40], [600, 40]]);
    assert.deepEqual([selected(after.editor), after.editor.chart.cleanup[0]?.startMs], ['cleanup', 3000]);
    const chosen = on(selectCleanup(song, song.chart.cleanup[0]!.id));
    assert.equal(selected(drag(chosen, [[50, 200]]).stage.editor), 'none');
  });
});

describe('the loop', () => {
  const loopOf = ({ editor: { loop } }: Stage) => loop && [loop.startBeat, loop.endBeat];

  test('Shift or Ctrl and a drag on the ruler, in both directions; ten beats at least', () => {
    for (const keys of [{ shift: true }, { mod: true }]) {
      assert.deepEqual(loopOf(drag(stage, [[203, 480], [500, 480]], keys).stage), [20, 50]);
      assert.deepEqual(loopOf(drag(stage, [[500, 480], [203, 300]], keys).stage), [20, 50]);
      assert.deepEqual(loopOf(drag(stage, [[500, 480]], keys).stage), [50, 60]);
    }
  });

  test('its ends, also while the song plays', () => {
    const looped = on(setLoop(song, 40, 80));
    for (const playback of [paused, playing]) {
      assert.deepEqual(loopOf(drag(looped, [[404, 300], [354, 300]], {}, playback).stage), [35, 80]);
      assert.deepEqual(loopOf(drag(looped, [[796, 300], [100, 300]], {}, playback).stage), [40, 50]);
    }
  });

  test('the ends of a marked range without a loop, on the ruler', () => {
    const marked = on(markRange(markRange(song, 'in', 40), 'out', 80));
    const moved = drag(marked, [[404, 480], [354, 480]]).stage.editor;
    assert.deepEqual([moved.range, moved.loop], [{ inBeat: 35, outBeat: 80 }, null]);
    assert.equal(drag(marked, [[404, 300], [354, 300]]).stage.editor.range, marked.editor.range, 'below it is not in the way');
  });

  test('beyond the edge the view scrolls; the end stays on the screen', () => {
    const { stage: after } = drag(stage, [[500, 480], [1040, 480]], { shift: true });
    assert.deepEqual([after.view.scrollX, loopOf(after)], [56, [50, 106]]);
  });
});

describe('the playhead', () => {
  test('is dragged with its sound and let go, inside the song', () => {
    const { effects, stage: after } = drag(stage, [[965, 200], [900, 200], [100, 200]]);
    assert.deepEqual(effects, [
      { do: 'scrub', ms: 5800 }, { do: 'scrub', ms: 5500 }, { do: 'scrub', ms: 1500 }, { do: 'scrub', ms: 1500 }, { do: 'scrubEnd' },
    ]);
    assert.equal(after.editor, song);
  });

  test('comes to a press on the ruler and goes along with it; while the song plays it only jumps', () => {
    assert.deepEqual(drag(stage, [[50, 480], [100, 480]]).effects,
      [{ do: 'scrub', ms: 1250 }, { do: 'scrub', ms: 1500 }, { do: 'scrub', ms: 1500 }, { do: 'scrubEnd' }]);
    assert.deepEqual(drag(stage, [[50, 480], [100, 480]], {}, playing).effects, [{ do: 'seek', ms: 1250 }]);
  });

  test('beyond the edge the view scrolls and it stays at the edge', () => {
    const { stage: after, effects } = drag(stage, [[965, 200], [1040, 200]]);
    assert.deepEqual([after.view.scrollX, effects.at(-2)], [56, { do: 'scrub', ms: 6280 }]);
  });
});

describe('the rubber band', () => {
  test('Ctrl and a drag from an empty place: what it touches joins the selection', () => {
    const from = on(select(song, 3));
    assert.deepEqual(selected(drag(from, [[90, yOf(58)], [105, yOf(60)]], { mod: true }).stage.editor), [0, 3]);
    assert.deepEqual(selected(drag(from, [[190, yOf(58)], [110, yOf(63)]], { mod: true }).stage.editor), [0, 1, 3]);
    assert.deepEqual(selected(drag(from, [[90, yOf(58)]], { mod: true }).stage.editor), [3]);
  });

  test('a note counts with the height it is drawn with', () => {
    const below = (y: number) => selected(drag(stage, [[90, y + 40], [130, y]], { mod: true }).stage.editor);
    assert.deepEqual([below(yOf(60) + 6), below(yOf(60) + 7)], [[0], 'none']);
  });
});

describe('picking and aligning', () => {
  test('GAP snaps to the grid; the view keeps its moment', () => {
    const { stage: after } = drag(on(togglePick(song, 'gap')), [[124, yOf(60)]]);
    assert.deepEqual([after.editor.chart.gapMs, after.editor.pickMode, after.view.scrollX], [1600, null, -120]);
  });

  test('refused: the mode goes on', () => {
    const { stage: after } = drag(on(togglePick(song, 'start')), [[200, 200]]);
    assert.deepEqual([after.editor.pickMode, after.editor.chart.startSec, after.gesture], ['start', null, null]);
  });

  test('a downbeat marker is dragged freely; let go, the grid and GAP move', () => {
    const { during, stage: after } = drag(on(toggleAlign(song)), [[320, 5], [324, 5]]);
    assert.equal(during.editor.chart, song.chart);
    assert.ok(Math.abs(shownDownbeat(during) - 0.4) < 1e-9);
    assert.deepEqual([after.editor.chart.gapMs, Math.round(after.editor.chart.downbeatOffsetMs!), steps(after.editor)], [1020, 1020, 1]);
    assert.equal(after.editor.aligning, true);
    const playingToo = drag(on(pickDownbeat(song, 0)), [[0, 5], [4, 5]], {}, { ...playing, metronome: true });
    assert.equal(playingToo.stage.editor.chart.gapMs, 1020);
  });
});

describe('snapping', () => {
  // Six pixels a beat: a note can miss its neighbour by one
  const near = (editor: EditorState = song) => stageOf(editor, { zoom: 6 });
  const x = (beat: number) => beat * 6;
  const moved = (from: Stage, fromBeat: number, pitch: number, byBeats: number, keys = {}) => {
    const { during, stage: after } = drag(from, [[x(fromBeat), yOf(pitch)], [x(fromBeat + byBeats), yOf(pitch)]], keys);
    return { snapped: during.gesture?.snapped, notes: notes(after), steps: steps(after.editor), after };
  };

  test('a note goes to the one beside it, with either end, as one undo step', () => {
    // Its end, 14, comes to 24 and to the line break at 25
    const { snapped, notes: [first], steps: count } = moved(near(), 12, 60, 10);
    assert.deepEqual([snapped, first, count], [25, ': 14 4 62 b_', 1]);
    assert.ok(moved(near(), 12, 60, 10).notes.includes(': 21 4 60 a'));
  });

  test('the ends of a marked range without a loop: to a note, and a note to them', () => {
    const marked = markRange(markRange(song, 'in', 2), 'out', 40);
    // Beat 2 is dragged to 9: a note begins at 10
    const { during } = drag(near(marked), [[x(2), 480], [x(9), 480]]);
    assert.deepEqual([during.editor.range?.inBeat, during.gesture?.snapped], [10, 10]);
    assert.equal(moved(near(markRange(song, 'in', 5)), 12, 60, -4).snapped, 5);
  });

  test('not when it is switched off, nor with Alt, also pressed on the way; then beat by beat', () => {
    for (const { snapped, notes: list, steps: count } of [
      moved({ ...near(), snapping: false }, 12, 60, 10), moved(near(), 12, 60, 10, { alt: true }),
    ]) assert.deepEqual([snapped, list.includes(': 20 4 60 a'), count], [null, true, 1]);
    const held = pointerDown(near(), paused, at(x(12), yOf(60))).stage;
    const snapped = pointerMove(held, at(x(22), yOf(60))).stage;
    const free = pointerMove(snapped, at(x(22), yOf(60), { alt: true })).stage;
    assert.deepEqual([snapped.gesture?.snapped, free.gesture?.snapped], [25, null]);
  });

  test('an edge, a line break, a flag and the loop; the line shows only where something has got to', () => {
    assert.ok(moved(near(), 33.7, 64, 61).notes.includes(': 30 66 64 c_'), 'to the playhead at 96');
    assert.ok(moved(near(), 25, 50, 4).notes.includes('- 30'));
    assert.equal(moved(near(addFlag(song, 50)), 50, 50, -15).after.editor.flags[0]?.beat, 34);
    assert.equal(moved(near(setLoop(song, 40, 80)), 40, 50, -5).after.editor.loop?.startBeat, 34);
    assert.equal(moved(near(), 33.7, 64, -12).snapped, null, 'the note keeps a beat');
  });

  test('a cleanup range and the playhead, which are not on whole beats, only within reach', () => {
    const range = (by: number) => drag(stage, [[400, 40], [400 + by, 40]]).stage.editor.chart.cleanup[0]!.startMs;
    assert.deepEqual([range(-56), range(-50)], [2700, 2750]);
    assert.deepEqual(drag(stage, [[965, 200], [303, 200]]).effects[1], { do: 'scrub', ms: 2500 });
    assert.deepEqual(drag({ ...stage, snapping: false }, [[965, 200], [303, 200]]).effects[1], { do: 'scrub', ms: 2515 });
  });
});

describe('the blade', () => {
  const blade = (editor: EditorState = song): Stage => ({ ...stageOf(editor), blade: true });

  test('a click splits the note there, at a whole beat, as one undo step', () => {
    const { stage: after, effects } = drag(blade(), [[128, yOf(60)]]);
    assert.deepEqual(notes(after).slice(0, 3), [': 10 3 60 a', ': 13 1 60 ~', ': 14 4 62 b_']);
    assert.deepEqual([steps(after.editor), effects, after.gesture], [1, [], null]);
    assert.deepEqual(show(undo(after.editor)), before);
  });

  test('a second click there, one at the edge, and a note of one beat change nothing', () => {
    const once = drag(blade(), [[128, yOf(60)]]).stage;
    assert.deepEqual(notes(drag(once, [[128, yOf(60)]]).stage), notes(once));
    assert.deepEqual([notes(drag(blade(), [[103, yOf(60)]]).stage), notes(drag(once, [[135, yOf(60)]]).stage)], [before, notes(once)]);
  });

  test('nothing is dragged with it; elsewhere, with Alt and while the song plays a click moves the playhead', () => {
    assert.deepEqual(notes(drag(blade(), [[128, yOf(60)], [300, yOf(66)]]).stage).length, 5);
    assert.deepEqual(notes(drag(blade(), [[252, 200], [282, 200]]).stage), before);
    for (const [x, y, keys, playback] of [[250, 200, {}, paused], [128, yOf(60), { alt: true }, paused], [128, yOf(60), {}, playing]] as const) {
      const { stage: after, effects } = drag(blade(), [[x, y]], keys, playback);
      assert.deepEqual([notes(after), effects], [before, [{ do: 'seek', ms: 1000 + x * 5 }]]);
    }
  });

  test('also where the playhead stands over the note', () => {
    assert.equal(notes(drag(blade(), [[120, yOf(60)]], {}, { ...paused, playheadMs: 1600 }).stage)[0], ': 10 2 60 a');
  });
});

describe('what interrupts a drag', () => {
  const moving = pointerMove(pointerDown(stage, paused, at(120, yOf(60))).stage, at(200, yOf(62))).stage;

  test('taken back: everything is as before', () => {
    const { stage: after, effects } = cancelGesture(moving);
    assert.deepEqual([notes(after), steps(after.editor), after.gesture, effects], [before, 0, null, [{ do: 'toneEnd' }]]);
    assert.equal(cancelGesture(after).stage, after);
  });

  test('an answer of the engine isn\'t lost', () => {
    const changed = drag(stage, [[320, yOf(64)], [330, yOf(64)]]).stage;
    const held = pointerMove(pointerDown(changed, paused, at(120, yOf(60))).stage, at(200, yOf(60))).stage;
    const saved = changeEditor(held, editor => markSaved(editor, changed.editor));
    assert.equal(unsaved(saved.editor).chart, true);
    const { stage: after } = pointerUp(saved, at(120, yOf(60)));
    assert.equal(unsaved(after.editor).chart, false);
    assert.equal(changeEditor(changed, editor => markSaved(editor, editor)).gesture, null);
  });

  test('a second button; the pointer leaving the canvas', () => {
    assert.equal(pointerDown(moving, paused, at(300, 300)).stage.gesture, moving.gesture);
    assert.equal(pointerLeave(moving), moving);
    assert.equal(pointerLeave({ ...stage, pointer: { x: 1, y: 1 } }).pointer, null);
  });

  test('its cursor stays', () => assert.equal(cursorOf({ ...moving, pointer: { x: 5, y: 490 } }, paused), 'move'));
});

describe('double click, menu, wheel, keys', () => {
  test('a double click on an empty place selects the nearest note, on a note it changes nothing', () => {
    assert.deepEqual(selected(doubleClick(stage, paused, at(350, 200)).editor), [3]);
    const one = on(select(song, 0));
    assert.equal(doubleClick(one, paused, at(120, yOf(60))), one);
    assert.deepEqual(selected(doubleClick(stage, { ...playing, playheadMs: 1600 }, at(350, 200)).editor), [0]);
  });

  test('the menu selects what it is for; a group stays', () => {
    const open = (from: Stage, x: number, y: number) => openMenu(from, paused, at(x, y, { button: 2 }));
    const { stage: after, effects } = open(stage, 120, yOf(60));
    assert.deepEqual([selected(after.editor), effects],
      [[0], [{ do: 'openMenu', target: { on: 'note', id: 0, beat: 12 }, at: { x: 120, y: yOf(60) } }]]);
    const group = on(select(song, 0, 1));
    assert.deepEqual([selected(open(group, 120, yOf(60)).stage.editor), selected(open(group, 50, 200).stage.editor)], [[0, 1], [0, 1]]);
    assert.deepEqual([selected(open(after, 50, 200).stage.editor), selected(open(after, 250, 200).stage.editor)], ['none', [2]]);
    assert.equal(selected(open(stage, 500, 40).stage.editor), 'cleanup');
    assert.deepEqual(openMenu(stage, playing, at(120, yOf(60))), { stage, effects: [] });
  });

  test('the wheel: sideways, with Shift too, and zoom around the pointer with Ctrl', () => {
    const turn = (deltaX: number, deltaY: number, keys = {}) =>
      wheel(stage, { x: 300, y: 200, deltaX, deltaY, shift: false, mod: false, ...keys }).view;
    assert.deepEqual([turn(30, 5).scrollX, turn(0, 100).scrollX, turn(1, 0).scrollX, turn(0, 100, { shift: true }).scrollX], [30, 0, 0, 100]);
    const zoomed = turn(0, -200, { mod: true });
    assert.deepEqual([Math.round(zoomed.zoom * 10) / 10, Math.round(beatToX(zoomed, 30))], [16.5, 300]);
    assert.equal(wheel(stage, { x: 0, y: 0, deltaX: 0, deltaY: 50, shift: false, mod: false }), stage);
  });

  test('what the keys need to know', () => {
    const { hover, ...rest } = keyContext({ ...stage, pointer: { x: 123, y: yOf(61) + 3 } }, paused);
    assert.deepEqual(rest, { playheadBeat: 96, step: 1, visible: { from: 0, to: 100 } });
    assert.deepEqual(hover, { beat: 12, pitch: 61 });
    assert.equal(keyContext({ ...stage, pointer: { x: -1, y: 5 } }, paused).hover, null);
  });

  test('a DOM event as a press', () => {
    const event = { clientX: 110, clientY: 60, button: 0, shiftKey: false, altKey: false, ctrlKey: false, metaKey: true };
    assert.deepEqual(pressOf(event, { left: 10, top: 20 }), at(100, 40, { mod: true }));
  });

  test('cut notes can still be clicked around', () => {
    assert.deepEqual(drag(on(cut(select(song, 0))), [[50, 200]]).effects, [{ do: 'seek', ms: 1250 }]);
    assert.deepEqual(selected(drag(on(copy(select(song, 0))), [[160, yOf(62)]]).stage.editor), [1]);
  });
});
