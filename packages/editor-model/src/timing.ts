/** The beat grid: BPM, GAP, the downbeat and the metronome, START and END. Rules: creator/docs/architecture/recalculation.md. */
import { beatOfMs, isBreak, isNote, msOfBeat, regridNotes, requantize } from '@uk/chart';
import type { ChartElement, Grid } from '@uk/chart';
import { change, clamp, commit, gridOf, isDuetSong, msAt, refuse } from './state.ts';
import type { Chart, EditorState, Metronome, PickMode } from './state.ts';

// ──── The visible grid ────

/** UltraStar beats in a quarter note: the power of two that puts the tempo nearest to 120. */
export const beatsPerQuarter = (bpm: number): number => (bpm > 0 ? 2 ** Math.round(Math.log2(bpm / 30)) : 8);

/** The distance of the grid lines to snap to, in beats. `zoom`: pixels per beat; far out only eighth notes are drawn. */
export function gridStep(bpm: number, zoom: number): number {
  return zoom >= 4 ? 1 : Math.max(1, beatsPerQuarter(bpm) / 2);
}

export const snapTo = (beat: number, step: number): number => Math.round(beat / step) * step + 0; // + 0: no -0

// ──── BPM and GAP ────

type Markers = Pick<EditorState, 'flags' | 'loop' | 'range'>;

/** Flags, the loop and the marked range on another grid: they stay at their moment in the song. */
export function regridMarkers({ flags, loop, range }: Markers, from: Grid, to: Grid): Markers {
  if (from.bpm === to.bpm && from.gapMs === to.gapMs) return { flags, loop, range };
  const beat = (old: number) => beatOfMs(msOfBeat(old, from), to);
  const end = (old: number | null) => (old === null ? null : beat(old));
  return {
    flags: flags.map(f => ({ ...f, beat: Math.round(beatOfMs(f.timeMs, to)) })),
    loop: loop && { startBeat: beat(loop.startBeat), endBeat: beat(loop.endBeat) },
    range: range && { inBeat: end(range.inBeat), outBeat: end(range.outBeat) },
  };
}

/** Everything on a new grid, at its moment in the song. */
function setGrid(state: EditorState, to: Grid): EditorState {
  const { chart } = state;
  const from = gridOf(chart);
  const rebuilt = requantize(chart.notes, chart.rawTimings, from, to, {
    bpmChanged: from.bpm !== to.bpm, isDuet: isDuetSong(state),
  });
  let { nextId } = state;
  let notes: ChartElement[];
  if (!rebuilt) {
    notes = regridNotes(chart.notes, from, to);
  } else if (rebuilt.notes.every((n, i) => n.id === chart.notes[i]?.id)) {
    notes = rebuilt.notes;
  } else {
    // Rebuilt with new ids, counted up in the order of the old elements: each gets its own back, so it stays selected
    const ids = new Map<number, number>();
    for (const kind of [isNote, isBreak]) {
      const old = chart.notes.filter(kind);
      const rebuiltOnes = rebuilt.notes.filter(kind).sort((a, b) => a.id - b.id);
      for (const [i, n] of rebuiltOnes.entries()) ids.set(n.id, old[i]?.id ?? nextId++);
    }
    notes = rebuilt.notes.map(n => ({ ...n, id: ids.get(n.id)! }));
  }
  const { anchorBeat } = chart.metronome;
  return commit(state, {
    bpm: to.bpm, gapMs: to.gapMs, notes,
    rawTimings: rebuilt?.rawTimings ?? chart.rawTimings,
    metronome: { ...chart.metronome, anchorBeat: anchorBeat === null ? null : beatOfMs(msOfBeat(anchorBeat, from), to) },
  }, { nextId, ...regridMarkers(state, from, to) });
}

/** Whether to warn about a BPM: UltraStar's is four times the musical tempo. Below 100 it is refused, below 200 the user
 * should confirm it. */
export function bpmConcern(bpm: number): 'tooLow' | 'low' | null {
  return !(bpm >= 100) ? 'tooLow' : bpm < 200 ? 'low' : null;
}

export function setBpm(state: EditorState, bpm: number): EditorState {
  if (bpmConcern(bpm) === 'tooLow') return refuse(state, { code: 'bpmTooLow', bpm });
  return bpm === state.chart.bpm ? state : setGrid(state, { bpm, gapMs: state.chart.gapMs });
}

/** The moment of `beat` becomes beat 0. It may lie after the first note, not before the song. */
export function setGap(state: EditorState, beat: number): EditorState {
  const gapMs = Math.round(msAt(state, beat));
  if (gapMs < 0) return refuse(state, { code: 'beforeSong' });
  return gapMs === state.chart.gapMs ? state : setGrid(state, { bpm: state.chart.bpm, gapMs });
}

// ──── The tapper ────

const TAP_PAUSE_MS = 3000;

/** The taps with one more; a longer pause begins anew. Times in ms. */
export function tap(taps: readonly number[], nowMs: number): number[] {
  const last = taps.at(-1);
  return last !== undefined && nowMs - last > TAP_PAUSE_MS ? [nowMs] : [...taps, nowMs];
}

const tenths = (value: number) => Math.round(value * 10) / 10;

/** The tempo tapped, null before the second tap. */
export function tappedBpm(taps: readonly number[]): number | null {
  const span = (taps.at(-1) ?? 0) - (taps[0] ?? 0);
  return span > 0 ? tenths((taps.length - 1) / span * 60000) : null;
}

export const TAP_MULTIPLIERS: readonly number[] = [1, 2, 3, 4, 5, 6, 7, 8];

/** The BPM a multiplier makes of the tapped tempo; `bpmConcern` says which to disable or confirm. */
export const multipliedBpm = (tapped: number, multiplier: number): number => tenths(tapped * multiplier);

export const applyTappedBpm = (state: EditorState, tapped: number, multiplier: number): EditorState =>
  setBpm(state, multipliedBpm(tapped, multiplier));

// ──── Downbeat and metronome ────

export const DEFAULT_METRONOME: Metronome = { anchorBeat: null, numerator: 4, denominator: 4, speed: 1 };

/** A beat that starts a measure. */
export function downbeatBeat({ metronome, downbeatOffsetMs, ...chart }: Chart): number {
  if (metronome.anchorBeat !== null) return metronome.anchorBeat;
  return downbeatOffsetMs === null ? 0 : Math.round(beatOfMs(downbeatOffsetMs, chart));
}

/** Beats between two clicks and between two accented ones. */
export function metronomeIntervals({ bpm, metronome }: Chart): { click: number; measure: number } {
  const click = beatsPerQuarter(bpm) * 4 / metronome.denominator / metronome.speed;
  return { click, measure: click * metronome.numerator };
}

/** The picked beat starts a measure. */
export function pickDownbeat(state: EditorState, beat: number): EditorState {
  const { chart } = state;
  if (beat === chart.metronome.anchorBeat) return state;
  return commit(state, {
    metronome: { ...chart.metronome, anchorBeat: beat }, downbeatOffsetMs: msAt(state, beat),
  });
}

/** Time signature and speed (¼ to 8). Only with a downbeat. */
export function setMetronome(state: EditorState, change: Partial<Omit<Metronome, 'anchorBeat'>>): EditorState {
  const before = state.chart.metronome;
  const metronome = { ...before, ...change };
  metronome.speed = clamp(metronome.speed, 0.25, 8);
  const valid = metronome.numerator > 0 && metronome.denominator > 0;
  const same = metronome.numerator === before.numerator && metronome.denominator === before.denominator
    && metronome.speed === before.speed;
  return before.anchorBeat === null || !valid || same ? state : commit(state, { metronome });
}

export const SIGNATURE_NUMERATORS: readonly number[] = [2, 3, 4, 5, 6, 7, 9, 12];
export const SIGNATURE_DENOMINATORS: readonly number[] = [2, 4, 5, 8, 16];

/** No downbeat, 4/4, normal speed. */
export function resetDownbeat(state: EditorState): EditorState {
  const { metronome, downbeatOffsetMs } = state.chart;
  if (metronome.anchorBeat === null && downbeatOffsetMs === null) return state;
  return commit(state, { metronome: DEFAULT_METRONOME, downbeatOffsetMs: null });
}

/**
 * Grid alignment: a downbeat marker was dragged by `beats` (a fraction). The grid moves along: GAP goes to the nearest
 * beat of the new grid, half a beat at most. Notes and line breaks keep their beats, so they move with GAP; flags keep
 * their moments. While dragging, only draw the marker at `downbeatBeat + beats`.
 */
export function alignGrid(state: EditorState, beats: number): EditorState {
  if (beats === 0) return state;
  const { chart } = state;
  const from = gridOf(chart);
  const downbeatOffsetMs = msOfBeat(downbeatBeat(chart) + beats, from);
  const beatMs = 15000 / chart.bpm;
  let gapMs = downbeatOffsetMs + Math.round((chart.gapMs - downbeatOffsetMs) / beatMs) * beatMs;
  if (Math.round(gapMs) < 0) gapMs += beatMs;
  const to = { bpm: chart.bpm, gapMs: Math.round(gapMs) };
  const { flags } = regridMarkers(state, from, to);
  return commit(state, {
    gapMs: to.gapMs, downbeatOffsetMs,
    metronome: { ...chart.metronome, anchorBeat: beatOfMs(downbeatOffsetMs, to) },
  }, { flags });
}

/** Ctrl+B: the downbeat markers to drag, or no longer. Also without a downbeat set: then GAP is one. */
export function toggleAlign(state: EditorState): EditorState {
  return change(state, { aligning: !state.aligning, pickMode: null });
}

// ──── START and END ────

/** The first note's moment in seconds; Infinity without notes. */
export function firstNoteSec(state: EditorState): number {
  const beats = state.chart.notes.filter(isNote).map(n => n.startBeat);
  return beats.length ? msAt(state, Math.min(...beats)) / 1000 : Infinity;
}

/** Notes before START score nothing in the game. Moving notes or GAP can bring this about later. */
export const startPastFirstNote = (state: EditorState): boolean =>
  state.chart.startSec !== null && state.chart.startSec > firstNoteSec(state);

/** #START, null to remove it. Refused after the first note. */
export function setStart(state: EditorState, startSec: number | null): EditorState {
  if (startSec === state.chart.startSec) return state;
  if (startSec !== null && startSec < 0) return refuse(state, { code: 'beforeSong' });
  if (startSec !== null && startSec > firstNoteSec(state)) return refuse(state, { code: 'startAfterFirstNote' });
  return commit(state, { startSec });
}

/** #END, null to remove it. */
export function setEnd(state: EditorState, endMs: number | null): EditorState {
  if (endMs === state.chart.endMs) return state;
  if (endMs !== null && endMs < 0) return refuse(state, { code: 'beforeSong' });
  return commit(state, { endMs });
}

// ──── Picking one of them on the canvas ────

/** The next click sets it; the same command again cancels. Not while playing. */
export function togglePick(state: EditorState, mode: PickMode): EditorState {
  if (state.pickMode === mode) return change(state, { pickMode: null });
  const { selection } = state;
  return change(state, { pickMode: mode, aligning: false, selection: selection.kind === 'notes' ? selection : { kind: 'none' } });
}

/** The click: GAP and the downbeat go to the nearest grid line (`step` apart), START and END exactly there. Refused, the
 * mode goes on. */
export function pick(state: EditorState, beat: number, step = 1): EditorState {
  const { pickMode } = state;
  if (!pickMode) return state;
  const ms = Math.round(msAt(state, beat));
  const next = pickMode === 'gap' ? setGap(state, snapTo(beat, step))
    : pickMode === 'downbeat' ? pickDownbeat(state, snapTo(beat, step))
      : pickMode === 'start' ? setStart(state, ms / 1000) : setEnd(state, ms);
  return next !== state && next.revision === state.revision ? next : { ...next, pickMode: null };
}

