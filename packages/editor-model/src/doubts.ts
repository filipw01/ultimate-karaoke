/** What the engine wasn't sure about when it wrote the draft, as places in the chart of now. They stand next to the chart's own problems. */
import { BOTH, isBreak, isNote } from '@uk/chart';
import type { ChartNote } from '@uk/chart';
import type { Doubt } from '@uk/engine-client/doubt';
import { beatAt, byStart, change, endOf, msAt } from './state.ts';
import type { EditorState } from './state.ts';

export interface DoubtPlace {
  readonly kind: Doubt['kind'];
  readonly beat: number;
  /** null: about the whole song. */
  readonly endBeat: number | null;
  /** The line's notes; none where there are no notes, and for the whole song. */
  readonly ids: readonly number[];
  readonly doubt: Doubt;
}

/** So far a line's first note may have been moved. Farther away it is another line. */
const NEAR_MS = 400;
/** A note that covers so much of singing without notes has settled it. */
const COVERED_MS = 100;

/** Tells them apart when the song is opened again. A new draft has its lines at other times. */
export const doubtKey = (doubt: Doubt): string => {
  switch (doubt.kind) {
    case 'lyrics': return `lyrics ${doubt.artist} - ${doubt.title}`;
    case 'tempo': return `tempo ${doubt.bpm}`;
    default: return `${doubt.kind} ${doubt.startMs}`;
  }
};

export const setDoubts = (state: EditorState, doubts: readonly Doubt[]): EditorState => change(state, { doubts, notice: state.notice });

/** Those still open, of the song first. A chart that is marked done has none, and one that was acted on is gone. */
export function openDoubts(state: EditorState): DoubtPlace[] {
  if (!state.song.draft || !state.doubts.length) return [];
  const notes = state.chart.notes.filter(isNote).sort(byStart);
  return state.doubts.flatMap(doubt => placeOf(state, notes, doubt) ?? []).sort((a, b) => Number(b.endBeat === null) - Number(a.endBeat === null) || a.beat - b.beat);
}

function placeOf(state: EditorState, notes: readonly ChartNote[], doubt: Doubt): DoubtPlace | null {
  const { kind } = doubt;
  switch (kind) {
    case 'tempo': case 'lyrics': {
      const changed = kind === 'tempo' && Math.abs(state.chart.bpm - doubt.bpm) > 0.1;
      return changed ? null : { kind, beat: notes[0]?.startBeat ?? 0, endBeat: null, ids: [], doubt };
    }
    case 'unsung': {
      const covered = notes.some(n => Math.min(msAt(state, endOf(n)), doubt.endMs) - Math.max(msAt(state, n.startBeat), doubt.startMs) > COVERED_MS);
      return covered ? null : { kind, beat: beatAt(state, doubt.startMs), endBeat: beatAt(state, doubt.endMs), ids: [], doubt };
    }
    case 'unsure': case 'long': {
      const line = lineAt(state, notes, doubt.startMs);
      const first = line.find(n => Math.abs(msAt(state, n.startBeat) - doubt.startMs) <= NEAR_MS);
      if (!first) return { kind, beat: beatAt(state, doubt.startMs), endBeat: beatAt(state, doubt.startMs), ids: [], doubt };
      // It was divided, or words were taken out
      if (kind === 'long' && line.filter(n => !n.syllable.trim().startsWith('~')).length < doubt.syllables) return null;
      return { kind, beat: line[0]!.startBeat, endBeat: Math.max(...line.map(endOf)), ids: line.map(n => n.id), doubt };
    }
  }
}

/** The notes between two line breaks, around the one that is nearest. */
function lineAt(state: EditorState, notes: readonly ChartNote[], ms: number): readonly ChartNote[] {
  const away = (n: ChartNote) => Math.abs(msAt(state, n.startBeat) - ms);
  const near = notes.reduce<ChartNote | null>((best, n) => (best && away(best) <= away(n) ? best : n), null);
  if (!near) return [];
  const breaks = state.chart.notes.filter(isBreak).filter(b => b.singer == null || b.singer === BOTH || near.singer === BOTH || b.singer === near.singer);
  const from = Math.max(-Infinity, ...breaks.filter(b => b.startBeat <= near.startBeat).map(b => b.startBeat));
  const to = Math.min(Infinity, ...breaks.filter(b => b.startBeat > near.startBeat).map(b => b.startBeat));
  return notes.filter(n => n.startBeat >= from && n.startBeat < to && n.singer === near.singer);
}
