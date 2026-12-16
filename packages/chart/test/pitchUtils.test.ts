import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  buildPitchSplitGroups, groupPitchFrames, medianPitch, mergePlaceholderNotes, splitPlaceholderNotesByPitchRuns,
  trimPlaceholdersAgainstNotes,
} from '../src/pitchUtils.ts';

const note = (startBeat: number, duration: number, pitch = 60, id = 1) => ({ id, startBeat, duration, pitch, syllable: 'la ' });
/** Frames `gap` beats apart from `start`, one per pitch. */
const frames = (start: number, pitches: number[], gap = 1) => pitches.map((pitch, i) => ({ beat: start + i * gap, pitch }));
const placed = (notes: { startBeat: number; duration: number; pitch: number }[]) => notes.map(n => [n.startBeat, n.duration, n.pitch]);

test('the median is the middle value, the upper one of two, and C4 without values', () => {
  assert.equal(medianPitch([70, 50, 60]), 60);
  assert.equal(medianPitch([50, 60]), 60);
  assert.equal(medianPitch([9, 10, 100]), 10);   // sorted as numbers, not as text
  assert.equal(medianPitch([]), 60);
  assert.equal(medianPitch(null), 60);
});

test('the median leaves the list as it was', () => {
  const values = [3, 1, 2];
  medianPitch(values);
  assert.deepEqual(values, [3, 1, 2]);
});

test('frames are grouped in song order, split at a pause or a jump', () => {
  assert.deepEqual(groupPitchFrames([]), []);
  const at = (beat: number, pitch = 60) => ({ beat, pitch });
  assert.deepEqual(groupPitchFrames([at(0.4), at(0), at(0.8)]), [[at(0), at(0.4), at(0.8)]]);
  assert.deepEqual(groupPitchFrames([at(0), at(0.5)]), [[at(0)], [at(0.5)]]);
  assert.deepEqual(groupPitchFrames([at(0, 60), at(0.2, 62), at(0.4, 65)]), [[at(0, 60), at(0.2, 62)], [at(0.4, 65)]]);
});

test('the limits of a group can be given', () => {
  const list = frames(0, [60, 64], 2);
  assert.equal(groupPitchFrames(list).length, 2);
  assert.equal(groupPitchFrames(list, 2, 4).length, 1);
});

test('a slow glide stays one group: each frame is compared with the one before', () => {
  assert.equal(groupPitchFrames(frames(0, [60, 62, 64, 66, 68], 0.25)).length, 1);
});

test('placeholder notes that touch at about one pitch become one note at the average pitch', () => {
  assert.deepEqual(placed(mergePlaceholderNotes([note(4, 4, 63), note(0, 4, 60)])), [[0, 8, 62]]);
  assert.deepEqual(placed(mergePlaceholderNotes([note(0, 4), note(5, 4)])), [[0, 4, 60], [5, 4, 60]]);
  assert.deepEqual(placed(mergePlaceholderNotes([note(0, 4, 60), note(4, 4, 64)])), [[0, 4, 60], [4, 4, 64]]);
  assert.deepEqual(mergePlaceholderNotes([]), []);
});

test('a short note inside a long one does not shorten it', () => {
  assert.deepEqual(placed(mergePlaceholderNotes([note(0, 10), note(2, 2)])), [[0, 10, 60]]);
});

test('merging changes the first note of a group itself', () => {
  const first = note(0, 4);
  const [merged] = mergePlaceholderNotes([first, note(4, 4)]);
  assert.equal(merged, first);
  assert.equal(first.duration, 8);
});

test('placeholders keep only what no fixed note covers', () => {
  const trim = (placeholder: ReturnType<typeof note>, ...fixed: ReturnType<typeof note>[]) => {
    const { trimmed, dropped, split } = trimPlaceholdersAgainstNotes([placeholder], fixed);
    return { notes: trimmed.map(n => [n.startBeat, n.duration]), dropped, split };
  };
  assert.deepEqual(trim(note(0, 8)), { notes: [[0, 8]], dropped: 0, split: 0 });
  assert.deepEqual(trim(note(0, 8), note(8, 4)), { notes: [[0, 8]], dropped: 0, split: 0 });   // only touching
  assert.deepEqual(trim(note(0, 8), note(6, 4)), { notes: [[0, 6]], dropped: 0, split: 0 });
  assert.deepEqual(trim(note(4, 8), note(0, 6)), { notes: [[6, 6]], dropped: 0, split: 0 });
  assert.deepEqual(trim(note(0, 8), note(3, 2)), { notes: [[0, 3], [5, 3]], dropped: 0, split: 1 });
  assert.deepEqual(trim(note(2, 4), note(0, 8)), { notes: [], dropped: 1, split: 0 });
  assert.deepEqual(trim(note(0, 12), note(8, 2), note(2, 2)), { notes: [[0, 2], [4, 4], [10, 2]], dropped: 0, split: 1 });
});

test('trimming keeps the other fields and the given notes, and rounds outwards to whole beats', () => {
  const placeholder = { ...note(0.5, 3.2), id: 7 };
  const { trimmed } = trimPlaceholdersAgainstNotes([placeholder], []);
  assert.deepEqual(trimmed, [{ ...placeholder, startBeat: 0, duration: 4 }]);
  assert.equal(placeholder.startBeat, 0.5);
  assert.deepEqual(trimPlaceholdersAgainstNotes([], [note(0, 4)]), { trimmed: [], dropped: 0, split: 0 });
});

test('a clear pitch change makes two groups', () => {
  const { runStats, stableRuns, splitGroups } = buildPitchSplitGroups(
    [...frames(0, [60, 60, 61, 60]), ...frames(4, [65, 65, 65, 65])], 0, 8, 1);
  assert.deepEqual(runStats, [
    { pitch: 60, frameCount: 4, startBeat: 0, endBeat: 4, duration: 4 },
    { pitch: 65, frameCount: 4, startBeat: 4, endBeat: 8, duration: 4 },
  ]);
  assert.deepEqual(stableRuns, runStats);
  assert.deepEqual(splitGroups, runStats);
});

test('one stray frame is not a stable run, and a run stops at the note\'s edges', () => {
  const found = buildPitchSplitGroups([...frames(0, [60, 60, 60]), { beat: 3, pitch: 72 }], 1, 3, 1);
  assert.deepEqual(found.runStats.map(run => [run.startBeat, run.endBeat]), [[1, 3], [3, 3]]);
  assert.equal(found.stableRuns.length, 1);
  assert.deepEqual(buildPitchSplitGroups([], 0, 4, 1), { runStats: [], stableRuns: [], splitGroups: [] });
});

test('runs at nearly the same pitch after a pause are one group', () => {
  const { stableRuns, splitGroups } = buildPitchSplitGroups([...frames(0, [60, 60, 60]), ...frames(6, [61, 61, 61])], 0, 9, 1);
  assert.equal(stableRuns.length, 2);
  assert.deepEqual(splitGroups, [{ pitch: 60, frameCount: 3, startBeat: 0, endBeat: 9, duration: 9 }]);
});

test('a placeholder with two pitches is split, its other fields kept', () => {
  const pool = [...frames(0, [60, 60, 60, 60]), ...frames(4, [65, 65, 65, 65, 65])];
  const { notes, split } = splitPlaceholderNotesByPitchRuns([note(0, 9)], pool, 0, 8, 0.4);
  assert.equal(split, 1);
  assert.deepEqual(placed(notes), [[0, 3, 60], [4, 4, 65]]);
  assert.ok(notes.every(n => n.id === 1 && n.syllable === '... '));
});

test('a placeholder at one pitch, or without frames, stays the same note', () => {
  const steady = note(0, 8);
  const silent = note(20, 8);
  const { notes, split } = splitPlaceholderNotesByPitchRuns([silent, steady], frames(0, [60, 60, 61, 60, 60]), 0, 30, 1);
  assert.equal(split, 0);
  assert.equal(notes[0], steady);   // in song order
  assert.equal(notes[1], silent);
  assert.deepEqual(splitPlaceholderNotesByPitchRuns([], [], 0, 8, 1), { notes: [], split: 0 });
});

test('as in the original: the last part of a split note gets the frame gap twice and can end after the note', () => {
  const pool = [...frames(0, [60, 60, 60, 60]), ...frames(4, [65, 65, 65, 65])];
  const { notes } = splitPlaceholderNotesByPitchRuns([note(0, 8)], pool, 0, 8, 1);
  assert.deepEqual(placed(notes), [[0, 4, 60], [4, 5, 65]]);   // ends at 9, the placeholder ended at 8
});
