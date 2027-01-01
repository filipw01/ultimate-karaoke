/** Flags, the loop, session notes, and going from place to place. */
import { chartProblems, isNote } from '@uk/chart';
import type { ChartNote, ChartProblem } from '@uk/chart';
import type { Doubt } from '@uk/engine-client/doubt';
import { doubtKey, openDoubts } from './doubts.ts';
import type { DoubtPlace } from './doubts.ts';
import {
  NOTHING, beatAt, change, clamp, isEditable, msAt, selectIds, songBeats,
} from './state.ts';
import type { EditorState, Flag, Loop } from './state.ts';
import { beatsPerQuarter, snapTo } from './timing.ts';

// ──── Flags ────

const flagAt = (state: EditorState, id: number, beat: number): Flag => ({ id, beat, timeMs: Math.max(0, msAt(state, beat)) });

/** A new flag, selected. */
export function addFlag(state: EditorState, beat: number, step = 1): EditorState {
  const id = state.nextId;
  return change(state, {
    flags: [...state.flags, flagAt(state, id, snapTo(Math.round(beat), step))], nextId: id + 1, selection: { kind: 'flag', id },
  });
}

/** M: a flag at the playhead. What is selected stays selected, and two presses at one beat make one flag. */
export function addFlagHere(state: EditorState, beat: number): EditorState {
  if (state.flags.some(f => f.beat === Math.round(beat))) return state;
  return { ...addFlag(state, beat), selection: state.selection };
}

/** A flag to a beat, inside the song. */
export function moveFlag(state: EditorState, id: number, beat: number): EditorState {
  const { first, last } = songBeats(state);
  const to = clamp(Math.round(beat), first, last);
  const flag = state.flags.find(f => f.id === id);
  if (!flag || flag.beat === to) return state;
  return change(state, { flags: state.flags.map(f => (f === flag ? flagAt(state, id, to) : f)), selection: { kind: 'flag', id } });
}

/** A flag to the next visible grid line. */
export function nudgeFlag(state: EditorState, id: number, direction: 1 | -1, step = 1): EditorState {
  const flag = state.flags.find(f => f.id === id);
  return flag ? moveFlag(state, id, snapTo(flag.beat + direction * step, step)) : state;
}

export function deleteFlag(state: EditorState, id: number): EditorState {
  const flags = state.flags.filter(f => f.id !== id);
  if (flags.length === state.flags.length) return state;
  const { selection } = state;
  return change(state, { flags, selection: selection.kind === 'flag' && selection.id === id ? NOTHING : selection });
}

// ──── Session notes ────

export function setSessionNotes(state: EditorState, sessionNotes: string): EditorState {
  return sessionNotes === state.sessionNotes ? state : change(state, { sessionNotes });
}

// ──── The loop ────

export const MIN_LOOP_BEATS = 10;

/** R: the loop off, or a new one of a quarter note at the playhead, or in the middle of the view without it there. */
export function toggleLoop(state: EditorState, playheadBeat: number, visible: { from: number; to: number }): EditorState {
  if (state.loop) return clearLoop(state);
  const inView = playheadBeat >= visible.from && playheadBeat <= visible.to;
  const startBeat = Math.floor(inView ? playheadBeat : (visible.from + visible.to) / 2);
  return change(state, { loop: { startBeat, endBeat: startBeat + beatsPerQuarter(state.chart.bpm) } });
}

/** A loop dragged on the ruler, in either direction. A short one becomes long enough to hold. */
export function setLoop(state: EditorState, fromBeat: number, toBeat: number): EditorState {
  const startBeat = Math.round(Math.min(fromBeat, toBeat));
  const endBeat = Math.max(Math.round(Math.max(fromBeat, toBeat)), startBeat + MIN_LOOP_BEATS);
  return change(state, { loop: { startBeat, endBeat } });
}

/** One end dragged. */
export function moveLoopEdge(state: EditorState, edge: 'start' | 'end', beat: number): EditorState {
  if (!state.loop) return state;
  const { startBeat, endBeat } = state.loop;
  const to = Math.round(beat);
  const loop: Loop = edge === 'start' ? { startBeat: Math.min(to, endBeat - MIN_LOOP_BEATS), endBeat }
    : { startBeat, endBeat: Math.max(to, startBeat + MIN_LOOP_BEATS) };
  return loop.startBeat === startBeat && loop.endBeat === endBeat ? state : change(state, { loop });
}

/** The loop exactly on a cleanup range, as the regenerate window does. */
export function loopRange(state: EditorState, range: { startMs: number; endMs: number }): EditorState {
  return change(state, { loop: { startBeat: beatAt(state, range.startMs), endBeat: beatAt(state, range.endMs) } });
}

export function clearLoop(state: EditorState): EditorState {
  return state.loop ? change(state, { loop: null }) : state;
}

/** The loop in the song, for the audio and the engine; nothing before its start. */
export function loopMs(state: EditorState): { startMs: number; endMs: number } | null {
  return state.loop && {
    startMs: Math.max(0, msAt(state, state.loop.startBeat)), endMs: Math.max(0, msAt(state, state.loop.endBeat)),
  };
}

// ──── Going from place to place ────

/** The `,` and `.` keys: the beat of the previous (-1) or next (1) place from the playhead; the outermost one beyond them.
 * Places are the song's start, GAP, the loop's start, START and END, with `all` also line breaks, flags and cleanup ranges. */
export function nextPlace(state: EditorState, direction: 1 | -1, playheadBeat: number, all = false): number {
  const { notes, cleanup, startSec, endMs } = state.chart;
  const places = [
    beatAt(state, 0), 0,
    ...(state.loop ? [state.loop.startBeat] : []),
    ...(startSec !== null ? [beatAt(state, startSec * 1000)] : []),
    ...(endMs !== null ? [beatAt(state, endMs)] : []),
    ...(all ? [
      ...notes.filter(n => !isNote(n)).map(n => n.startBeat),
      ...state.flags.map(f => f.beat),
      ...cleanup.map(range => beatAt(state, range.startMs)),
    ] : []),
  ].sort((a, b) => a - b);
  const near = 0.05; // so a place doesn't hold the playhead
  return direction === 1
    ? places.find(beat => beat > playheadBeat + near) ?? places.at(-1)!
    : places.findLast(beat => beat < playheadBeat - near) ?? places[0]!;
}

/** What the ⚠ button goes through, in song order: what is probably wrong in the chart, and what the engine wasn't sure about. */
export const problemsOf = (state: EditorState): (ChartProblem | DoubtPlace)[] =>
  [...chartProblems(state.chart.notes).list, ...openDoubts(state)].sort((a, b) => a.beat - b.beat);

/** The ⚠ button: the next one is selected (if the user can edit the note) and told in `notice`. */
export function nextProblem(state: EditorState): EditorState {
  const list = problemsOf(state);
  const last = state.lastProblem;
  if (!list.length) return last ? change(state, { lastProblem: null }) : state;
  // After the last one shown, or where it was if it is solved by now
  const key = (p: ChartProblem | DoubtPlace) => ('doubt' in p ? doubtKey(p.doubt) : `${p.kind}:${p.ids.join()}`);
  const shown = last ? list.findIndex(p => key(p) === key(last)) : -1;
  const next = shown !== -1 ? shown + 1 : last ? list.findIndex(p => p.beat >= last.beat) : 0;
  const index = next === -1 || next === list.length ? 0 : next;
  const problem = list[index]!;
  const notes = state.chart.notes.filter(isNote).filter(n => problem.ids.includes(n.id));
  const note = notes.find(n => isEditable(state, n));
  return change(state, {
    lastProblem: problem,
    selection: note ? selectIds([note.id]) : NOTHING,
    notice: {
      code: 'problem', problem, index: index + 1, total: list.length,
      ...(note || !notes.length ? {} : { singer: state.activeSinger === 1 ? 2 : 1 }),
    },
  });
}

/** It is fine as it is: not marked any more. Without `doubt` all of them. */
export function dismissDoubts(state: EditorState, doubt?: Doubt): EditorState {
  const doubts = doubt ? state.doubts.filter(d => doubtKey(d) !== doubtKey(doubt)) : [];
  return doubts.length === state.doubts.length ? state : change(state, { doubts });
}

/** The notes whose text contains `query`, in song order: those the user can edit. */
export function findNotes(state: EditorState, query: string): ChartNote[] {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return [];
  return state.chart.notes.filter(isNote)
    .filter(n => isEditable(state, n) && n.syllable.trim().toLowerCase().includes(wanted));
}

/** The next (1) or previous (-1) of `count` matches, round and round. */
export const nextMatch = (index: number, direction: 1 | -1, count: number): number =>
  (count ? (index + direction + count) % count : 0);

