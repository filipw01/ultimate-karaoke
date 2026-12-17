/**
 * Cleanup ranges: where the vocals are muted, or were sung again ("recorded"). They are in ms, so the beat grid doesn't
 * move them, and they never overlap. What the engine has to do to the vocals for a change is in `audioEdits`.
 */
import { NOTHING, clamp, commit, refuse } from './state.ts';
import type { CleanupRange, EditorState } from './state.ts';
import { loopMs } from './markers.ts';

const MIN_MS = 50;
/** Kept between two ranges when one is moved. */
const GAP_MS = 10;
/** Ranges this close can be joined. */
export const JOIN_MS = 150;

const inTime = (ranges: readonly CleanupRange[]): CleanupRange[] => ranges.toSorted((a, b) => a.startMs - b.startMs);

export const cleanupById = (state: EditorState, id: number): CleanupRange | undefined =>
  state.chart.cleanup.find(range => range.id === id);

const replace = (state: EditorState, changed: CleanupRange) =>
  inTime(state.chart.cleanup.map(range => (range.id === changed.id ? changed : range)));

/** A new muted range from `startMs`, selected: half a second, or exactly the loop when it starts inside it. */
export function addCleanup(state: EditorState, startMs: number): EditorState {
  const loop = loopMs(state);
  const [from, to] = loop && startMs >= loop.startMs && startMs <= loop.endMs ? [loop.startMs, loop.endMs]
    : [startMs, startMs + Math.max(500, 15000 / state.chart.bpm)];
  const id = state.nextId;
  const range: CleanupRange = { id, startMs: from, endMs: Math.max(to, from + MIN_MS), recorded: false };
  if (state.chart.cleanup.some(other => range.startMs < other.endMs && range.endMs > other.startMs)) {
    return refuse(state, { code: 'cleanupOverlap' });
  }
  return commit(state, { cleanup: inTime([...state.chart.cleanup, range]) }, {
    nextId: id + 1, selection: { kind: 'cleanup', id },
  });
}

/** A range moved, or one end of it, by ms (a drag: see `moveNotes`). It stays between its neighbours and inside the song,
 * and 50 ms long at least. A recorded range stays where it was sung. */
export function moveCleanup(state: EditorState, id: number, what: 'range' | 'start' | 'end', byMs: number): EditorState {
  const range = cleanupById(state, id);
  if (!range || range.recorded) return state;
  const others = state.chart.cleanup.filter(r => r.id !== id);
  const before = others.findLast(r => r.endMs <= range.startMs);
  const after = others.find(r => r.startMs >= range.endMs);
  const songMs = state.songDurationSec > 0 ? state.songDurationSec * 1000 : Infinity;
  const first = before ? before.endMs + GAP_MS : 0;
  const last = Math.min(after ? after.startMs - GAP_MS : Infinity, songMs);
  let { startMs, endMs } = range;
  if (what === 'range') {
    startMs = clamp(startMs + byMs, first, last - (endMs - startMs));
    endMs = startMs + range.endMs - range.startMs;
  } else if (what === 'start') {
    startMs = Math.min(Math.max(first, startMs + byMs), endMs - MIN_MS);
  } else {
    endMs = Math.max(Math.min(last, endMs + byMs), startMs + MIN_MS);
  }
  // Already closer to a neighbour than the gap: a step must not push it the other way
  const wrongWay = (startMs - range.startMs) * byMs < 0 || (endMs - range.endMs) * byMs < 0;
  if (wrongWay || (startMs === range.startMs && endMs === range.endMs)) return state;
  return commit(state, { cleanup: replace(state, { ...range, startMs, endMs }) }, { selection: { kind: 'cleanup', id } });
}

/** The selected range with the arrow keys, by beats. */
export function nudgeCleanup(state: EditorState, what: 'range' | 'start' | 'end', beats: number): EditorState {
  const { selection, chart } = state;
  return selection.kind === 'cleanup' ? moveCleanup(state, selection.id, what, beats * 15000 / chart.bpm) : state;
}

/** One range as two at a moment inside it; both stay muted or recorded. The right one is selected. */
export function splitCleanup(state: EditorState, id: number, atMs: number): EditorState {
  const range = cleanupById(state, id);
  if (!range) return state;
  if (atMs <= range.startMs + MIN_MS || atMs >= range.endMs - MIN_MS) return refuse(state, { code: 'cleanupEdge' });
  const right = { ...range, id: state.nextId, startMs: atMs };
  return commit(state, { cleanup: inTime([...replace(state, { ...range, endMs: atMs }), right]) }, {
    nextId: right.id + 1, selection: { kind: 'cleanup', id: right.id },
  });
}

/** A range and the next one as one, with what lies between them. */
export function joinCleanup(state: EditorState, leftId: number): EditorState {
  const { cleanup } = state.chart;
  const index = cleanup.findIndex(r => r.id === leftId);
  const [left, right] = [cleanup[index], cleanup[index + 1]];
  if (index === -1 || !left || !right) return state;
  if (right.startMs - left.endMs > JOIN_MS) return refuse(state, { code: 'cleanupTooFar' });
  if (left.recorded !== right.recorded) return refuse(state, { code: 'cleanupMixed' });
  const joined = { ...left, endMs: Math.max(left.endMs, right.endMs) };
  return commit(state, { cleanup: replace(state, joined).filter(r => r.id !== right.id) }, {
    selection: { kind: 'cleanup', id: leftId },
  });
}

/** The ranges the menu offers to join with the next one: on a range, with its neighbours; between two, those. */
export function joinable(state: EditorState, at: { id: number } | { ms: number }): CleanupRange[] {
  return state.chart.cleanup.filter((left, i, all) => {
    const right = all[i + 1];
    if (!right || right.startMs - left.endMs > JOIN_MS || left.recorded !== right.recorded) return false;
    return 'id' in at ? left.id === at.id || right.id === at.id : at.ms > left.endMs && at.ms < right.startMs;
  });
}

/** The vocals there are heard again as they were. */
export function deleteCleanup(state: EditorState, id: number): EditorState {
  if (!cleanupById(state, id)) return state;
  const { selection } = state;
  return commit(state, { cleanup: state.chart.cleanup.filter(r => r.id !== id) }, {
    selection: selection.kind === 'cleanup' && selection.id === id ? NOTHING : selection,
  });
}

/** Marks a range as sung again (the recording is in the edited vocals), or empties it: it is muted then. */
export function setRecorded(state: EditorState, id: number, recorded: boolean): EditorState {
  const range = cleanupById(state, id);
  return range && range.recorded !== recorded ? commit(state, { cleanup: replace(state, { ...range, recorded }) }) : state;
}

// ──── The vocals ────

export type AudioEdit =
  | { op: 'create' | 'delete' }
  | { op: 'mute' | 'restore'; start_ms: number; end_ms: number };

/**
 * What `/edit-vocal` has to do, in this order, after the ranges changed from `before` to `after`: by a command, by undo
 * or by redo. `hasEdited`: the edited vocals exist. A recording isn't in it: only recording itself writes one, so one that
 * was deleted or emptied doesn't come back with undo.
 */
export function audioEdits(before: readonly CleanupRange[], after: readonly CleanupRange[], hasEdited: boolean): AudioEdit[] {
  if (!after.length) return hasEdited ? [{ op: 'delete' }] : [];
  const kindAt = (ranges: readonly CleanupRange[], ms: number) => {
    const range = ranges.find(r => r.startMs <= ms && ms < r.endMs);
    return range ? (range.recorded ? 'recorded' : 'muted') : 'heard';
  };
  const bounds = [...new Set([...before, ...after].flatMap(r => [r.startMs, r.endMs]))].sort((a, b) => a - b);
  const edits: Extract<AudioEdit, { start_ms: number }>[] = [];
  for (const [i, start_ms] of bounds.slice(0, -1).entries()) {
    const end_ms = bounds[i + 1]!;
    const was = hasEdited ? kindAt(before, start_ms) : 'heard';
    const is = kindAt(after, start_ms);
    if (is === was || is === 'recorded') continue;
    const op = is === 'muted' ? 'mute' : 'restore';
    const last = edits.at(-1);
    if (last?.op === op && last.end_ms === start_ms) last.end_ms = end_ms;
    else edits.push({ op, start_ms, end_ms });
  }
  return hasEdited || !edits.length ? edits : [{ op: 'create' }, ...edits];
}

/** Where a recording was and is none any more. Old sessions have theirs in the vocals themselves: there the untouched ones have to
 * come back as well. */
export function lostRecordings(before: readonly CleanupRange[], after: readonly CleanupRange[]): { start_ms: number; end_ms: number }[] {
  const kept = after.filter(r => r.recorded);
  return before.filter(r => r.recorded).flatMap(({ startMs, endMs }) => {
    const lost: { start_ms: number; end_ms: number }[] = [];
    let from = startMs;
    for (const range of kept.filter(r => r.startMs < endMs && r.endMs > startMs)) {
      if (range.startMs > from) lost.push({ start_ms: from, end_ms: range.startMs });
      from = Math.max(from, range.endMs);
    }
    return from < endMs ? [...lost, { start_ms: from, end_ms: endMs }] : lost;
  });
}

// ──── The engine's format ────

/** As `/api/editor-data` has them; old sessions in beats. */
export interface StoredCleanup {
  start_ms?: number;
  end_ms?: number;
  start_beat?: number;
  end_beat?: number;
  patched?: boolean;
}

/** `allRecorded`: an old session with a recording, which didn't keep which range it was. */
export function readCleanup(
  stored: readonly StoredCleanup[], grid: { bpm: number; gapMs: number }, firstId: number, allRecorded: boolean,
): CleanupRange[] {
  const known = stored.some(s => s.patched !== undefined);
  const ranges: CleanupRange[] = [];
  for (const s of stored) {
    const ms = (value: number | undefined, beat: number | undefined) =>
      value ?? (beat === undefined ? NaN : grid.gapMs + beat * 15000 / grid.bpm);
    const [a, b] = [ms(s.start_ms, s.start_beat), ms(s.end_ms, s.end_beat)];
    if (!Number.isFinite(a) || !Number.isFinite(b)) continue;
    const startMs = Math.min(a, b);
    ranges.push({
      id: firstId + ranges.length, startMs, endMs: Math.max(a, b, startMs + MIN_MS),
      recorded: known ? !!s.patched : allRecorded,
    });
  }
  return inTime(ranges);
}

export const storedCleanup = (ranges: readonly CleanupRange[]): { start_ms: number; end_ms: number; patched: boolean }[] =>
  ranges.map(r => ({ start_ms: r.startMs, end_ms: r.endMs, patched: r.recorded }));
